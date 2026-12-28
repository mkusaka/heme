//! `pkg/toml/parse/core/document.blood`.
use crate::*;

pub(crate) fn parser_document(
    p: &mut Parser,
    s: &[u8],
    src: &str,
    focus: Focus,
    hit_focus: Focus,
    segs: &[SeekSeg],
    tagged: bool,
    out: &mut Bytes,
    stream_active: &mut bool,
) -> Result<Doc, Error> {
    let mut d: Doc = doc_with_hint(s.len() as u64, focus, hit_focus);
    d.tagged = tagged;
    let jmode: Mode = if tagged { Mode::Tagged } else { Mode::Parse };
    let n: u64 = s.len() as u64;
    let spec: Spec = p.spec;
    let mut at: u64 = p.at;
    let is_root_json: bool = matches!(focus, Focus::Json);
    let stream_saved_out: u64 = out.len() as u64;
    let mut stream_body_start: u64 = 0;
    let mut stream_node: u64 = 0;
    let mut stream_aborted: bool = false;
    let can_seek_tail_leaf: bool = matches!(hit_focus, Focus::Json | Focus::Keep)
        && segs.len() == 3
        && matches!(segs[2], SeekSeg::Key { .. });
    // Stack-cached active leaf table: avoids `Doc` indexing and `Vec<Field>` writes
    // for flat `<= 16`-key sections and resets in O(1) on repeated `[[array]]` headers.
    let mut a_starts: [u64; 32] = [0u64; 32];
    let mut a_lens: [u64; 32] = [0u64; 32];
    let mut a_shapes: [u8; 32] = [0u8; 32];
    let mut a_count: u64 = 0;
    let mut a_on: bool = matches!(focus, Focus::Skip | Focus::Json | Focus::Keep);
    let mut a_mode: u8 = if is_root_json {
        AMODE_JSON_NODE
    } else if matches!(focus, Focus::Keep) {
        AMODE_KEEP
    } else {
        AMODE_SKIP
    };
    let mut a_body: Bytes = Bytes::new();
    let mut a_in_pool: bool = is_root_json;
    let mut a_pool_start: u64 = 0;
    if is_root_json {
        a_body = std::mem::replace(&mut d.body_pool, Bytes::new());
    }
    let mut a_aot: bool = false;
    let mut a_aot_from: u64 = 0;
    let mut a_aot_len: u64 = 0;
    let mut a_aot_id: u64 = 0;
    let mut a_aot_count: u64 = 0;
    let mut a_aot_pfocus: u8 = 0;
    let mut a_aot_target: i64 = -2;
    let mut a_sel_from: u64 = 0;
    let mut a_sel_to: u64 = 0;
    let mut a_json_flat: bool = true;
    loop {
        if a_on {
            if a_mode == AMODE_SKIP {
                let stop_at: u64 = if a_aot_pfocus != 0 && a_aot_target >= 0 {
                    a_aot_target as u64
                } else if a_aot_pfocus != 0 && a_aot_target == -1 {
                    a_aot_count
                } else {
                    u64::MAX
                };
                let rc: u8 = run_skip_flat(
                    s,
                    &mut at,
                    d.header_depth,
                    spec,
                    &mut a_starts,
                    &mut a_lens,
                    &mut a_shapes,
                    &mut a_count,
                    a_aot,
                    a_aot_from,
                    a_aot_len,
                    &mut a_aot_count,
                    stop_at,
                );
                if rc == 1 {
                    return Err(err_at(s, at, "duplicate key"));
                }
                if rc == 2 {
                    at = finish_eol_slow(at, s)?;
                    continue;
                }
            } else if a_mode == AMODE_JSON_STREAM && a_json_flat {
                let prev_at: u64 = at;
                let init_chunk: u64 = if n > at {
                    n.wrapping_sub(at)
                        .wrapping_mul((if tagged { 3 } else { 1 }))
                        .wrapping_add(64)
                } else {
                    64
                };
                let rc: u8 = run_json_stream_flat(
                    s,
                    &mut at,
                    d.header_depth,
                    init_chunk,
                    &mut a_starts,
                    &mut a_lens,
                    &mut a_shapes,
                    &mut a_count,
                    a_aot,
                    a_aot_from,
                    a_aot_len,
                    &mut a_aot_count,
                    tagged,
                    out,
                );
                if rc == 1 {
                    return Err(err_at(s, at, "duplicate key"));
                }
                if rc == 2 {
                    at = finish_eol_slow(at, s)?;
                    continue;
                }
                if at == prev_at && at < n && s[at as usize] != b'[' {
                    a_json_flat = false;
                }
            } else if a_mode == AMODE_JSON_NODE
                && (a_in_pool || !is_root_json)
                && a_json_flat
                && at < n
                && is_bare(s[at as usize])
            {
                let prev_at: u64 = at;
                // Seek-to-JSON bodies (`!is_root_json`) live in the node's own `body` and keep the
                // flat batch path; only promoted non-tail bodies inside root `.Json` (`a_in_pool == false`
                // with pools on) grow from local demand via the per-key path.
                let init_chunk: u64 = if tagged { 512 } else { 256 };
                if a_in_pool {
                    let allow_full: bool = d.header_node.raw != ROOT.raw
                        || stream_aborted
                        || (a_body.len() as u64).wrapping_sub(a_pool_start) >= 4096;
                    ensure_body_cap(&mut a_body, &d, allow_full, init_chunk);
                }
                let rc: u8 = run_json_stream_flat(
                    s,
                    &mut at,
                    d.header_depth,
                    init_chunk,
                    &mut a_starts,
                    &mut a_lens,
                    &mut a_shapes,
                    &mut a_count,
                    a_aot,
                    a_aot_from,
                    a_aot_len,
                    &mut a_aot_count,
                    tagged,
                    &mut a_body,
                );
                if rc == 1 {
                    return Err(err_at(s, at, "duplicate key"));
                }
                if rc == 2 {
                    at = finish_eol_slow(at, s)?;
                    continue;
                }
                if at == prev_at && at < n && s[at as usize] != b'[' {
                    a_json_flat = false;
                }
            } else if a_mode == AMODE_SEEK_LEAF {
                let target_name: &str = match &segs[2] {
                    SeekSeg::Key { name, .. } => name,
                    _ => "",
                };
                let target_key = target_name.as_bytes();
                let mut sel_cleared: bool = false;
                let rc: u8 = run_seek_leaf_flat(
                    s,
                    &mut at,
                    d.header_depth,
                    spec,
                    target_key,
                    &mut a_starts,
                    &mut a_lens,
                    &mut a_shapes,
                    &mut a_count,
                    a_aot,
                    a_aot_from,
                    a_aot_len,
                    &mut a_aot_count,
                    &mut a_sel_from,
                    &mut a_sel_to,
                    &mut sel_cleared,
                );
                if sel_cleared {
                    d.selected = None;
                }
                if rc == 1 {
                    return Err(err_at(s, at, "duplicate key"));
                }
                if rc == 2 {
                    at = finish_eol_slow(at, s)?;
                    continue;
                }
            } else if a_mode == AMODE_KEEP {
                let rc: u8 = run_keep_flat(
                    s, src, spec, &mut at, &mut d, a_aot, a_aot_from, a_aot_len, a_aot_id,
                );
                if rc == 1 {
                    return Err(err_at(s, at, "duplicate key"));
                }
                if rc == 2 {
                    at = finish_eol_slow(at, s)?;
                    if node_field_count(&d.nodes[d.header_node.raw as usize]) != 0 {
                        a_on = false;
                        a_aot = false;
                    }
                    continue;
                }
                a_on = false;
                a_aot = false;
            }
        }
        while at < n {
            let ws: u8 = s[at as usize];
            if ws != 32 && ws != 9 && ws != 10 {
                break;
            }
            at = at.wrapping_add(1);
        }
        if at >= n {
            break;
        }
        let c: u8 = s[at as usize];
        // Fast path: bare-key flat assignment in the active leaf table.
        if a_on && a_mode != AMODE_KEEP && is_bare(c) && a_count < 32 {
            let kf: u64 = at;
            let kt: u64 = scan_bare_end(s, at);
            let mut i: u64 = kt;
            if scan_assign_ws(&mut i, s) {
                let klen: u64 = kt.wrapping_sub(kf);
                let mut sh: u8 = FAST_SCALAR;
                let mut ok: bool = true;
                if a_mode == AMODE_SKIP {
                    let vs: u64 = i;
                    if i < n && s[i as usize] == b'"' {
                        let ve: u64 = scan_plain_str_at(s, i);
                        if ve > 0 {
                            i = ve;
                        } else {
                            sh = check_value_fast(&mut i, s, d.header_depth, spec);
                            ok = sh != FAST_FAIL;
                        }
                    } else {
                        sh = check_value_fast(&mut i, s, d.header_depth, spec);
                        ok = sh != FAST_FAIL;
                    }
                    if !ok {
                        i = vs;
                        sh = check_value_exact(&mut i, s, d.header_depth, spec)? as u8;
                    }
                } else if a_mode == AMODE_JSON_STREAM {
                    sh = emit_flat_json_kv(
                        out,
                        a_count > 0,
                        s,
                        kf,
                        kt,
                        &mut i,
                        d.header_depth,
                        spec,
                        jmode,
                    )?;
                } else if a_mode == AMODE_JSON_NODE {
                    if a_in_pool {
                        let allow_full: bool = d.header_node.raw != ROOT.raw
                            || stream_aborted
                            || (a_body.len() as u64).wrapping_sub(a_pool_start) >= 4096;
                        ensure_body_cap(&mut a_body, &d, allow_full, 128);
                    }
                    sh = emit_flat_json_kv(
                        &mut a_body,
                        a_count > 0,
                        s,
                        kf,
                        kt,
                        &mut i,
                        d.header_depth,
                        spec,
                        jmode,
                    )?;
                } else {
                    // AMODE_SEEK_LEAF: trailing key segment `segs[2]` in `pkg[-1].field` with `hit_focus == .Json`.
                    let want_match: bool = match &segs[2] {
                        SeekSeg::Key { name, .. } => {
                            klen == name.len() as u64
                                && rt::bytes::eq(&s[kf as usize..kt as usize], name.as_bytes())
                        }
                        _ => false,
                    };
                    let ve: u64 = if i < n && s[i as usize] == b'"' {
                        scan_plain_str_at(s, i)
                    } else {
                        0
                    };
                    if ve > 0 {
                        if want_match {
                            a_sel_from = i;
                            a_sel_to = ve;
                        }
                        i = ve;
                    } else if !want_match {
                        let vs: u64 = i;
                        sh = check_value_fast(&mut i, s, d.header_depth, spec);
                        if sh == FAST_FAIL {
                            i = vs;
                            sh = check_value_exact(&mut i, s, d.header_depth, spec)? as u8;
                        }
                    } else if matches!(hit_focus, Focus::Json) {
                        a_sel_to = 0;
                        d.selected_json.clear();
                        let vs: u64 = i;
                        sh = {
                            let depth = d.header_depth;
                            scan_value_fast(&mut i, s, depth, spec, jmode, &mut d.selected_json)
                        };
                        if sh == FAST_FAIL {
                            i = vs;
                            d.selected_json.clear();
                            sh = {
                                let depth = d.header_depth;
                                value_exact(&mut i, s, depth, spec, jmode, &mut d.selected_json)
                            }? as u8;
                        }
                        d.selected = Some(Selected::RawJson);
                    } else {
                        a_sel_to = 0;
                        let mut vp = Parser {
                            at: i,
                            mode: Mode::Parse,
                            spec,
                            eol: EolMode::Lf,
                        };
                        let val: Value = parser_value_src(&mut vp, s, src, d.header_depth)?;
                        i = vp.at;
                        sh = if is_composite_val(&val) {
                            FAST_COMPOSITE
                        } else {
                            FAST_SCALAR
                        };
                        d.selected = Some(Selected::Closed(val));
                    }
                }
                if has_flat_key32(s, a_starts, a_lens, a_count, &s[kf as usize..kt as usize]) {
                    return Err(err_at(s, kf, "duplicate key"));
                }
                a_starts[a_count as usize] = kf;
                a_lens[a_count as usize] = klen;
                a_shapes[a_count as usize] = sh;
                a_count = a_count.wrapping_add(1);
                if i < n && s[i as usize] == b'\n' {
                    at = i.wrapping_add(1);
                } else {
                    at = finish_eol_slow(i, s)?;
                }
                continue;
            }
        }
        // Fast path: repeated top-level `[[key]]` array-of-tables header matching active item.
        if c == b'['
            && a_on
            && a_mode != AMODE_KEEP
            && a_aot
            && at.wrapping_add(a_aot_len).wrapping_add(4) <= n
            && s[at.wrapping_add(1) as usize] == b'['
        {
            let kf: u64 = at.wrapping_add(2);
            let kt: u64 = kf.wrapping_add(a_aot_len);
            if s[kt as usize] == b']'
                && s[kt.wrapping_add(1) as usize] == b']'
                && rt::bytes::eq(
                    &s[a_aot_from as usize..a_aot_from.wrapping_add(a_aot_len) as usize],
                    &s[kf as usize..kt as usize],
                )
            {
                let after: u64 = kt.wrapping_add(2);
                if a_mode == AMODE_SKIP {
                    if a_aot_pfocus == 0
                        || a_aot_target == -2
                        || (a_aot_target >= 0 && a_aot_count != a_aot_target as u64)
                    {
                        a_count = 0;
                        a_aot_count = a_aot_count.wrapping_add(1);
                        if after < n && s[after as usize] == b'\n' {
                            at = after.wrapping_add(1);
                        } else {
                            at = finish_eol_slow(after, s)?;
                        }
                        continue;
                    }
                } else if a_mode == AMODE_JSON_STREAM {
                    emit_obj_sep(out);
                    a_count = 0;
                    a_aot_count = a_aot_count.wrapping_add(1);
                    a_json_flat = true;
                    if after < n && s[after as usize] == b'\n' {
                        at = after.wrapping_add(1);
                    } else {
                        at = finish_eol_slow(after, s)?;
                    }
                    continue;
                } else if a_mode == AMODE_JSON_NODE {
                    if a_in_pool {
                        let allow_full: bool = d.header_node.raw != ROOT.raw
                            || stream_aborted
                            || (a_body.len() as u64).wrapping_sub(a_pool_start) >= 4096;
                        ensure_body_cap(&mut a_body, &d, allow_full, 64);
                    }
                    emit_obj_sep(&mut a_body);
                    a_count = 0;
                    a_aot_count = a_aot_count.wrapping_add(1);
                    a_json_flat = true;
                    if after < n && s[after as usize] == b'\n' {
                        at = after.wrapping_add(1);
                    } else {
                        at = finish_eol_slow(after, s)?;
                    }
                    continue;
                } else if a_mode == AMODE_SEEK_LEAF {
                    a_count = 0;
                    a_aot_count = a_aot_count.wrapping_add(1);
                    a_sel_to = 0;
                    d.selected = None;
                    if after < n && s[after as usize] == b'\n' {
                        at = after.wrapping_add(1);
                    } else {
                        at = finish_eol_slow(after, s)?;
                    }
                    continue;
                }
            }
        }
        if c == b'#' {
            at = at.wrapping_add(1);
            while at < n {
                at = scan_ctrl_stop(s, at);
                if at >= n {
                    break;
                }
                let cb: u8 = s[at as usize];
                if cb == b'\n' {
                    at = at.wrapping_add(1);
                    break;
                }
                if cb == b'\t' {
                    at = at.wrapping_add(1);
                    continue;
                }
                return Err(err_at(s, at, "control character in a comment"));
            }
            continue;
        }
        // Flush active leaf cache and abort direct output streaming before general handling.
        if a_on && a_mode != AMODE_KEEP {
            let cur_raw: u64 = d.header_node.raw;
            if a_aot {
                d.arrays[a_aot_id as usize].count = a_aot_count;
            }
            if a_mode == AMODE_JSON_NODE {
                active_body_commit(&mut d, cur_raw, a_in_pool, a_pool_start, &mut a_body);
            } else if a_mode == AMODE_JSON_STREAM && *stream_active {
                if out.len() as u64 > stream_body_start {
                    ensure_body_pool_full(&mut d);
                    node_append_bytes(
                        &mut d,
                        stream_node,
                        &out[stream_body_start as usize..out.len()],
                    );
                }
                out.truncate(stream_saved_out as usize);
                *stream_active = false;
                stream_aborted = true;
            } else if a_mode == AMODE_SEEK_LEAF && a_sel_to > a_sel_from {
                flush_seek_leaf(&mut d, s, hit_focus, a_sel_from, a_sel_to)?;
                a_sel_to = 0;
            }
            if a_count > 0 {
                let end_off: u64 = node_body_len(&d, cur_raw) << 3;
                if !pool_fields_batch(
                    &mut d, cur_raw, a_count, a_starts, a_lens, a_shapes, end_off,
                ) {
                    if d.nodes[cur_raw as usize].pool_len > 0 {
                        unpack_node_fields(&mut d, cur_raw, 4);
                    }
                    let existing: u64 = d.nodes[cur_raw as usize].fields.len() as u64;
                    let mut fields: Vec<Field> = if existing > 0 || (c == b'[' && a_aot) {
                        let mut f: Vec<Field> =
                            std::mem::replace(&mut d.nodes[cur_raw as usize].fields, Vec::new());
                        buf_reserve(&mut f, a_count);
                        f
                    } else {
                        Vec::with_capacity(
                            (if c == b'[' || at >= n {
                                a_count
                            } else {
                                a_count.wrapping_add(1)
                            }) as usize,
                        )
                    };
                    for j in 0..a_count {
                        let tag: u64 = if a_shapes[j as usize] == 0 {
                            TAG_SEALED_SCALAR
                        } else {
                            TAG_SEALED_COMPOSITE
                        };
                        fields.push_grown(Field {
                            from: a_starts[j as usize],
                            to: a_starts[j as usize].wrapping_add(a_lens[j as usize])
                                | KEY_JSON_SAFE,
                            payload: 0,
                            end_tag: end_off | tag,
                        });
                    }
                    let total: u64 = fields.len() as u64;
                    d.nodes[cur_raw as usize].fields = fields;
                    if total >= SMALL_TABLE_LIMIT {
                        index_or_grow_field(&mut d.nodes[cur_raw as usize], s, &d.decoded, total);
                    }
                }
                a_count = 0;
            }
            a_on = false;
            a_aot = false;
        }
        p.at = at;
        if c == b'[' {
            let mut h_array: bool = false;
            let mut h_single: bool = false;
            let mut h_kf: u64 = 0;
            let mut h_kt: u64 = 0;
            let mut h_arr_id: u64 = 0;
            parser_header_rule(
                p,
                s,
                segs,
                &mut d,
                &mut h_array,
                &mut h_single,
                &mut h_kf,
                &mut h_kt,
                &mut h_arr_id,
            )?;
            at = if p.at < n && s[p.at as usize] == b'\n' {
                p.at.wrapping_add(1)
            } else {
                finish_eol_slow(p.at, s)?
            };
            let cur_raw: u64 = d.header_node.raw;
            let cur_focus: Focus = d.nodes[cur_raw as usize].focus;
            if node_field_count(&d.nodes[cur_raw as usize]) == 0
                && !d.nodes[cur_raw as usize].has_open
                && d.nodes[cur_raw as usize].slots.is_empty()
            {
                if h_array && h_single {
                    let pf: Focus = d.arrays[h_arr_id as usize].focus;
                    if matches!(cur_focus, Focus::Skip) {
                        a_on = true;
                        a_mode = AMODE_SKIP;
                        a_aot = true;
                        a_aot_from = h_kf;
                        a_aot_len = h_kt.wrapping_sub(h_kf);
                        a_aot_id = h_arr_id;
                        a_aot_count = d.arrays[h_arr_id as usize].count;
                        a_aot_pfocus = if matches!(pf, Focus::Seek(..)) { 1 } else { 0 };
                        a_aot_target = if matches!(pf, Focus::Seek(..)) {
                            array_seek_target(pf, segs)
                        } else {
                            -2
                        };
                    } else if matches!(cur_focus, Focus::Json) && matches!(pf, Focus::Json) {
                        a_on = true;
                        a_aot = true;
                        a_aot_from = h_kf;
                        a_aot_len = h_kt.wrapping_sub(h_kf);
                        a_aot_id = h_arr_id;
                        a_aot_count = d.arrays[h_arr_id as usize].count;
                        a_aot_pfocus = 3;
                        a_aot_target = -2;
                        let is_top_aot: bool = rt::bytes::find_byte(s, h_kf, h_kt, b'.') >= h_kt;
                        if is_top_aot
                            && is_root_json
                            && !*stream_active
                            && !stream_aborted
                            && h_arr_id == 0
                            && d.arrays.len() == 1
                            && d.arrays[0].items.len() == 1
                            && d.nodes[ROOT.raw as usize].open_count == 1
                            && node_body_len(&d, cur_raw) == 0
                        {
                            let rlen: u64 = node_body_len(&d, ROOT.raw);
                            bytes_reserve(
                                out,
                                n.wrapping_sub(at)
                                    .wrapping_mul((if tagged { 3 } else { 1 }))
                                    .wrapping_add(rlen)
                                    .wrapping_add(64),
                            );
                            rt::push_byte(out, b'{');
                            rt::push_bytes(out, node_body_view(&d, ROOT.raw));
                            rt::push_bytes(out, &0x7b5bu16.to_le_bytes());
                            stream_body_start = out.len() as u64;
                            stream_node = cur_raw;
                            *stream_active = true;
                            a_mode = AMODE_JSON_STREAM;
                            a_json_flat = true;
                        } else {
                            a_mode = AMODE_JSON_NODE;
                            a_json_flat = true;
                            let begun: (bool, u64) =
                                active_body_begin(&mut d, cur_raw, &mut a_body);
                            a_in_pool = begun.0;
                            a_pool_start = begun.1;
                        }
                    } else if matches!(cur_focus, Focus::Keep)
                        && matches!(pf, Focus::Keep)
                        && matches!(focus, Focus::Keep)
                    {
                        a_on = true;
                        a_mode = AMODE_KEEP;
                        a_aot = true;
                        a_aot_from = h_kf;
                        a_aot_len = h_kt.wrapping_sub(h_kf);
                        a_aot_id = h_arr_id;
                        a_aot_count = d.arrays[h_arr_id as usize].count;
                    } else if let Focus::Seek(seg_i) = cur_focus
                        && seg_i == 2
                        && can_seek_tail_leaf
                        && is_tail_one(pf, segs)
                        && rt::bytes::find_byte(s, h_kf, h_kt, b'.') >= h_kt
                    {
                        a_on = true;
                        a_mode = AMODE_SEEK_LEAF;
                        a_aot = true;
                        a_aot_from = h_kf;
                        a_aot_len = h_kt.wrapping_sub(h_kf);
                        a_aot_id = h_arr_id;
                        a_aot_count = d.arrays[h_arr_id as usize].count;
                        a_aot_pfocus = 1;
                        a_aot_target = -1;
                    }
                } else if matches!(cur_focus, Focus::Skip | Focus::Json | Focus::Keep) {
                    a_on = true;
                    a_aot = false;
                    if matches!(cur_focus, Focus::Json) {
                        a_mode = AMODE_JSON_NODE;
                        a_json_flat = true;
                        let begun: (bool, u64) = active_body_begin(&mut d, cur_raw, &mut a_body);
                        a_in_pool = begun.0;
                        a_pool_start = begun.1;
                    } else if matches!(cur_focus, Focus::Keep) {
                        a_mode = AMODE_KEEP;
                    } else {
                        a_mode = AMODE_SKIP;
                    }
                }
            }
        } else {
            parser_key_value(p, s, src, segs, ValueScan::Fast, &mut d)?;
            let eol: u64 = skip_eol_inline(s, p.at);
            at = if eol != u64::MAX {
                eol
            } else {
                finish_eol_slow(p.at, s)?
            };
        }
    }
    if a_on && a_mode != AMODE_KEEP {
        if a_aot {
            d.arrays[a_aot_id as usize].count = a_aot_count;
        }
        if a_mode == AMODE_JSON_NODE {
            {
                let raw = d.header_node.raw;
                active_body_commit(&mut d, raw, a_in_pool, a_pool_start, &mut a_body)
            };
        } else if a_mode == AMODE_JSON_STREAM && *stream_active {
            rt::push_bytes(out, "}]}".as_bytes());
        } else if a_mode == AMODE_SEEK_LEAF && a_sel_to > a_sel_from {
            flush_seek_leaf(&mut d, s, hit_focus, a_sel_from, a_sel_to)?;
        }
    }
    p.at = at;
    Ok(d)
}

#[inline]
pub(crate) fn parser_close_header(p: &mut Parser, s: &[u8], array: bool) -> Result<(), Error> {
    if p.at >= s.len() as u64 || s[p.at as usize] != b']' {
        return Err(parser_bad(*p, s, "expected ']' to close the table header"));
    }
    p.at = p.at.wrapping_add(1);
    if array {
        if p.at >= s.len() as u64 || s[p.at as usize] != b']' {
            return Err(parser_bad(
                *p,
                s,
                "expected ']]' to close the array-of-tables header",
            ));
        }
        p.at = p.at.wrapping_add(1);
    };
    Ok(())
}

pub(crate) fn parser_header_rule(
    p: &mut Parser,
    s: &[u8],
    segs: &[SeekSeg],
    d: &mut Doc,
    out_array: &mut bool,
    out_single_bare: &mut bool,
    out_kf: &mut u64,
    out_kt: &mut u64,
    out_arr_id: &mut u64,
) -> Result<(), Error> {
    let mut i: u64 = p.at.wrapping_add(1);
    let array: bool = i < s.len() as u64 && s[i as usize] == b'[';
    if array {
        i = i.wrapping_add(1);
    }
    let hdr_start: u64 = i;
    let mut owner: NodeId = ROOT;
    let mut depth: u64 = 0;
    let mut tight_bare: bool = true;
    let mut cache_ok: bool = true;
    if d.hdr_len > 0
        && i.wrapping_add(d.hdr_len) < s.len() as u64
        && s[i.wrapping_add(d.hdr_len) as usize] == b'.'
        && bytes_eq_short(
            &s[i as usize..i.wrapping_add(d.hdr_len) as usize],
            &s[d.hdr_from as usize..d.hdr_from.wrapping_add(d.hdr_len) as usize],
        )
    {
        owner = NodeId { raw: d.hdr_node };
        depth = d.hdr_depth;
        i = i.wrapping_add(d.hdr_len.wrapping_add(1));
    } else if d.hdr_plen > 0
        && i.wrapping_add(d.hdr_plen) < s.len() as u64
        && s[i.wrapping_add(d.hdr_plen) as usize] == b'.'
        && bytes_eq_short(
            &s[i as usize..i.wrapping_add(d.hdr_plen) as usize],
            &s[d.hdr_pfrom as usize..d.hdr_pfrom.wrapping_add(d.hdr_plen) as usize],
        )
    {
        owner = NodeId { raw: d.hdr_pnode };
        depth = d.hdr_pdepth;
        i = i.wrapping_add(d.hdr_plen.wrapping_add(1));
    }
    loop {
        let before_ws: u64 = i;
        skip_ws_lf(&mut i, s);
        if i != before_ws {
            tight_bare = false;
        }
        let at: u64 = i;
        let is_b: bool = i < s.len() as u64 && is_bare(s[i as usize]);
        let key: KeyRef = if is_b {
            let end: u64 = scan_bare_end(s, i);
            i = end;
            KeyRef {
                from: at,
                to: end | KEY_JSON_SAFE,
            }
        } else {
            tight_bare = false;
            scan_key_ref(&mut i, s, p.spec, &mut d.decoded, &mut d.free_decoded)?
        };
        let after_key: u64 = i;
        skip_ws_lf(&mut i, s);
        if i != after_key {
            tight_bare = false;
        }
        if i >= s.len() as u64 || s[i as usize] != b'.' {
            p.at = i;
            parser_close_header(p, s, array)?;
            *out_array = array;
            *out_single_bare = tight_bare && is_b;
            *out_kf = hdr_start;
            *out_kt = key_end(key);
            doc_finish_header(d, s, segs, at, owner, depth, key, array, out_arr_id)?;
            if !array && cache_ok && tight_bare && is_b {
                d.hdr_from = hdr_start;
                d.hdr_len = (*out_kt).wrapping_sub(hdr_start);
                d.hdr_node = d.header_node.raw;
                d.hdr_depth = d.header_depth;
                if key.from > hdr_start {
                    d.hdr_pfrom = hdr_start;
                    d.hdr_plen = key.from.wrapping_sub(1).wrapping_sub(hdr_start);
                    d.hdr_pnode = owner.raw;
                    d.hdr_pdepth = depth;
                }
            }
            return Ok(());
        }
        let d0: u64 = depth;
        owner = doc_step_parent(d, s, segs, at, owner, key, &mut depth)?;
        if depth != d0.wrapping_add(1) {
            cache_ok = false;
        }
        i = i.wrapping_add(1);
    }
}

pub fn assignment(
    p: &mut Parser,
    s: &[u8],
    src: &str,
    segs: &[SeekSeg],
    depth: u64,
    owner: NodeId,
    at: u64,
    key: KeyRef,
    scan: ValueScan,
    d: &mut Doc,
) -> Result<(), Error> {
    let parent: Focus = d.nodes[owner.raw as usize].focus;
    let focus: Focus = key_focus(parent, segs, key, s, &d.decoded, d.hit_focus);
    let mut tag: u64 = TAG_SEALED_SCALAR;
    let mut payload: u64 = 0;
    if matches!(focus, Focus::Skip) {
        if matches!(scan, ValueScan::Exact) {
            let mut child = Parser {
                at: p.at,
                mode: Mode::Check,
                spec: p.spec,
                eol: p.eol,
            };
            let val: Value = parser_value(&mut child, s, depth)?;
            p.at = child.at;
            tag = if is_composite_val(&val) {
                TAG_SEALED_COMPOSITE
            } else {
                TAG_SEALED_SCALAR
            };
        } else {
            let mut i: u64 = p.at;
            let sh: u8 = if i < s.len() as u64 && s[i as usize] == b'"' {
                let ve: u64 = scan_plain_str_at(s, i);
                if ve > 0 {
                    i = ve;
                    FAST_SCALAR
                } else {
                    check_or_exact(&mut i, s, depth, p.spec)?
                }
            } else {
                check_or_exact(&mut i, s, depth, p.spec)?
            };
            p.at = i;
            tag = if sh == FAST_SCALAR {
                TAG_SEALED_SCALAR
            } else {
                TAG_SEALED_COMPOSITE
            };
        }
    } else if matches!(parent, Focus::Seek(..)) {
        let begin: u64 = match focus {
            Focus::Seek(seg_i) => seg_i,
            _ => segs.len() as u64,
        };
        if begin == segs.len() as u64 && matches!(focus, Focus::Json) {
            d.selected_json.clear();
            let mut i: u64 = p.at;
            let jm: Mode = if d.tagged { Mode::Tagged } else { Mode::Parse };
            let sh: u8 = if matches!(scan, ValueScan::Exact) {
                value_exact(&mut i, s, depth, p.spec, jm, &mut d.selected_json)? as u8
            } else {
                json_or_exact(&mut i, s, depth, p.spec, jm, &mut d.selected_json)?
            };
            p.at = i;
            d.selected = Some(Selected::RawJson);
            tag = if sh == FAST_SCALAR {
                TAG_SEALED_SCALAR
            } else {
                TAG_SEALED_COMPOSITE
            };
        } else {
            let (sh, result) = select_closed(p, s, depth, &segs[begin as usize..segs.len()])?;
            if let Some(hit) = result {
                d.selected = Some(Selected::Closed(hit));
            }
            tag = if sh == SHAPE_SCALAR {
                TAG_SEALED_SCALAR
            } else {
                TAG_SEALED_COMPOSITE
            };
        }
    } else if matches!(focus, Focus::Json) {
        let comma: bool = node_field_count(&d.nodes[owner.raw as usize]) > 0;
        let jm: Mode = if d.tagged { Mode::Tagged } else { Mode::Parse };
        let mut i: u64 = p.at;
        let mut sh: u8 = 0;
        if node_body_begin(d, owner.raw) {
            if !matches!(scan, ValueScan::Exact) && key_is_safe(key) {
                sh = emit_flat_json_kv(
                    &mut d.body_pool,
                    comma,
                    s,
                    key.from,
                    key_end(key),
                    &mut i,
                    depth,
                    p.spec,
                    jm,
                )?;
            } else {
                write_key_into(&mut d.body_pool, comma, s, &d.decoded, key);
                if matches!(scan, ValueScan::Exact) {
                    sh = value_exact(&mut i, s, depth, p.spec, jm, &mut d.body_pool)? as u8;
                } else {
                    sh = json_or_exact(&mut i, s, depth, p.spec, jm, &mut d.body_pool)?;
                }
            }
            node_body_commit(d, owner.raw, true);
        } else {
            if !matches!(scan, ValueScan::Exact) && key_is_safe(key) {
                sh = emit_flat_json_kv(
                    &mut d.nodes[owner.raw as usize].body,
                    comma,
                    s,
                    key.from,
                    key_end(key),
                    &mut i,
                    depth,
                    p.spec,
                    jm,
                )?;
            } else {
                write_key_into(
                    &mut d.nodes[owner.raw as usize].body,
                    comma,
                    s,
                    &d.decoded,
                    key,
                );
                if matches!(scan, ValueScan::Exact) {
                    sh = value_exact(
                        &mut i,
                        s,
                        depth,
                        p.spec,
                        jm,
                        &mut d.nodes[owner.raw as usize].body,
                    )? as u8;
                } else {
                    sh = json_or_exact(
                        &mut i,
                        s,
                        depth,
                        p.spec,
                        jm,
                        &mut d.nodes[owner.raw as usize].body,
                    )?;
                }
            }
        }
        p.at = i;
        tag = if sh == FAST_SCALAR {
            TAG_SEALED_SCALAR
        } else {
            TAG_SEALED_COMPOSITE
        };
    } else {
        let mut end_at: u64 = p.at;
        let mut packed_tag: u64 = scan_keep_scalar_at(
            s,
            &mut end_at,
            matches!(scan, ValueScan::Fast),
            &mut payload,
        );
        if packed_tag != 0 {
            p.at = end_at;
        } else {
            let val: Value = parser_value_src(p, s, src, depth)?;
            packed_tag = pack_keep_value(d, val, &mut payload);
        }
        let (mut kh, mut kslot): (u64, u64) = (0, 0);
        if field_lookup_doc(
            &d.nodes[owner.raw as usize],
            &d.field_pool,
            s,
            &d.decoded,
            key,
            &mut kh,
            &mut kslot,
        ) != 0
        {
            return Err(err_at(s, at, "duplicate key"));
        }
        append_field_raw_h(d, owner.raw, s, key, payload, packed_tag, kh, kslot);
        return Ok(());
    }
    let mut kh: u64 = 0;
    let mut kslot: u64 = 0;
    if field_lookup_doc(
        &d.nodes[owner.raw as usize],
        &d.field_pool,
        s,
        &d.decoded,
        key,
        &mut kh,
        &mut kslot,
    ) != 0
    {
        return Err(err_at(s, at, "duplicate key"));
    }
    append_field_h(d, owner.raw, s, key, tag, payload, kh, kslot);
    Ok(())
}

#[inline]
pub(crate) fn pack_keep_value(d: &mut Doc, val: Value, payload: &mut u64) -> u64 {
    match &val {
        Value::Int(iv) => {
            *payload = *iv as u64;
            return (INLINE_INT << 3u64) | TAG_INLINE_SCALAR;
        }
        Value::Float(fv) => {
            *payload = (*fv).to_bits();
            return (INLINE_FLOAT << 3u64) | TAG_INLINE_SCALAR;
        }
        Value::Bool(bv) => {
            return ((if *bv { INLINE_TRUE } else { INLINE_FALSE }) << 3u64) | TAG_INLINE_SCALAR;
        }
        _ => {}
    }
    let is_comp: bool = is_composite_val(&val);
    *payload = doc_push_value(d, val);
    if is_comp {
        TAG_CLOSED_COMPOSITE
    } else {
        TAG_CLOSED_SCALAR
    }
}

pub(crate) fn parse_keep_value_slow(
    s: &[u8],
    src: &str,
    at: &mut u64,
    depth: u64,
    spec: Spec,
    d: &mut Doc,
    payload: &mut u64,
) -> u64 {
    if *at < s.len() as u64 && s[*at as usize] == b'[' && src.len() == s.len() && depth < MAX_DEPTH
    {
        let mut items: Vec<Value> = Vec::new();
        let mut j: u64 = *at;
        if scan_plain_array_tree(s, src, &mut j, &mut items) {
            *at = j;
            *payload = doc_push_value(d, Value::Array(items));
            return TAG_CLOSED_COMPOSITE;
        }
    }
    let mut vp = Parser {
        at: *at,
        mode: Mode::Parse,
        spec,
        eol: EolMode::Lf,
    };
    let val: Value = match parser_value_src(&mut vp, s, src, depth) {
        Ok(v) => v,
        Err(Error { .. }) => return 0,
    };
    *at = vp.at;
    pack_keep_value(d, val, payload)
}

pub(crate) const POW10_EXACT: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// Clinger fast path: exact IEEE-754 rounding when mantissa has `<= 15` decimal digits and
/// `|exp| <= 22` (both `mantissa` and `10^|exp|` are exact in binary64).
pub(crate) fn scan_keep_float_tail(
    s: &[u8],
    dot: u64,
    neg: bool,
    iv0: u64,
    digs0: u64,
    fast: bool,
    out_at: &mut u64,
    payload: &mut u64,
) -> u64 {
    let n: u64 = s.len() as u64;
    if digs0 >= 15 || dot.wrapping_add(1) >= n || !is_digit(s[dot.wrapping_add(1) as usize]) {
        return 0;
    }
    let (mut k, mut iv, mut digs, mut flen): (u64, u64, u64, u64) =
        (dot.wrapping_add(1), iv0, digs0, 0);
    while k < n && digs < 15 && is_digit(s[k as usize]) {
        iv = iv
            .wrapping_mul(10)
            .wrapping_add(s[k as usize].wrapping_sub(b'0') as u64);
        digs = digs.wrapping_add(1);
        flen = flen.wrapping_add(1);
        k = k.wrapping_add(1);
    }
    let mut exp: i64 = 0i64.wrapping_sub(flen as i64);
    if k < n && (s[k as usize] == b'e' || s[k as usize] == b'E') {
        k = k.wrapping_add(1);
        let eneg: bool = k < n && s[k as usize] == b'-';
        if eneg || (k < n && s[k as usize] == b'+') {
            k = k.wrapping_add(1);
        }
        if k >= n || !is_digit(s[k as usize]) {
            return 0;
        }
        let mut ev: u64 = 0;
        while k < n && is_digit(s[k as usize]) {
            if ev < 100 {
                ev = ev
                    .wrapping_mul(10)
                    .wrapping_add(s[k as usize].wrapping_sub(b'0') as u64);
            }
            k = k.wrapping_add(1);
        }
        exp = exp.wrapping_add(if eneg {
            0i64.wrapping_sub(ev as i64)
        } else {
            ev as i64
        });
    }
    if exp < -22 || exp > 22 || (k < n && !is_keep_end(s[k as usize], fast)) {
        return 0;
    }
    let x: f64 = if exp >= 0 {
        iv as f64 * POW10_EXACT[exp as u64 as usize]
    } else {
        iv as f64 / POW10_EXACT[0i64.wrapping_sub(exp) as u64 as usize]
    };
    *payload = x.to_bits() | (if neg { 0x8000_0000_0000_0000 } else { 0 });
    *out_at = k;
    (INLINE_FLOAT << 3u64) | TAG_INLINE_SCALAR
}

#[inline(always)]
pub(crate) fn is_keep_end(b: u8, fast: bool) -> bool {
    if fast {
        is_stmt_end_byte(b)
    } else {
        b == b',' || b == b']' || b == b'}' || b == b' ' || b == b'\t' || b == b'\n'
    }
}

#[inline]
pub(crate) fn scan_keep_scalar_at(s: &[u8], at: &mut u64, fast: bool, payload: &mut u64) -> u64 {
    let i: u64 = *at;
    let n: u64 = s.len() as u64;
    if i >= n {
        return 0;
    }
    let vc: u8 = s[i as usize];
    if vc == b'"' {
        let ve: u64 = scan_plain_str_at(s, i);
        if ve > 0 {
            *payload = i.wrapping_add(1);
            *at = ve;
            return (ve.wrapping_sub(1) << 3u64) | TAG_SPAN_STR;
        }
    } else if vc == b'\'' {
        let ve: u64 = scan_plain_lit_at(s, i);
        if ve > 0 {
            *payload = i.wrapping_add(1);
            *at = ve;
            return (ve.wrapping_sub(1) << 3u64) | TAG_SPAN_STR;
        }
    } else if is_digit(vc) || vc == b'-' {
        let neg: bool = vc == b'-';
        let p0: u64 = if neg { i.wrapping_add(1) } else { i };
        if p0 >= n {
            return 0;
        }
        let c0: u8 = s[p0 as usize];
        if c0 == b'0' {
            let j: u64 = p0.wrapping_add(1);
            if j >= n || is_keep_end(s[j as usize], fast) {
                *payload = 0;
                *at = j;
                return (INLINE_INT << 3u64) | TAG_INLINE_SCALAR;
            }
            if s[j as usize] == b'.' {
                return scan_keep_float_tail(s, j, neg, 0, 1, fast, at, payload);
            }
            if !neg && (s[j as usize] == b'x' || s[j as usize] == b'o' || s[j as usize] == b'b') {
                let (mut ri, mut over, base, shift): (u64, bool, u64, u64) = (
                    j.wrapping_add(1),
                    false,
                    if s[j as usize] == b'x' {
                        16
                    } else if s[j as usize] == b'o' {
                        8
                    } else {
                        2
                    },
                    if s[j as usize] == b'x' {
                        4
                    } else if s[j as usize] == b'o' {
                        3
                    } else {
                        1
                    },
                );
                let mag: u64 = match scan_mag_pow2(&mut ri, s, base, shift, &mut over) {
                    Ok(v) => v,
                    Err(_) => return 0,
                };
                if !over
                    && mag <= 9223372036854775807
                    && (ri >= n || is_keep_end(s[ri as usize], fast))
                {
                    *payload = mag;
                    *at = ri;
                    return (INLINE_INT << 3u64) | TAG_INLINE_SCALAR;
                }
            }
        } else if is_digit(c0) {
            let (mut j, mut iv, mut digs, mut has_u): (u64, u64, u64, bool) =
                (p0.wrapping_add(1), c0.wrapping_sub(b'0') as u64, 1, false);
            while j < n && digs < 18 {
                let b: u8 = s[j as usize];
                if is_digit(b) {
                    iv = iv
                        .wrapping_mul(10)
                        .wrapping_add(b.wrapping_sub(b'0') as u64);
                    digs = digs.wrapping_add(1);
                    j = j.wrapping_add(1);
                } else if b == b'_'
                    && j.wrapping_add(1) < n
                    && is_digit(s[j.wrapping_add(1) as usize])
                {
                    has_u = true;
                    j = j.wrapping_add(1);
                } else {
                    break;
                }
            }
            if j >= n || is_keep_end(s[j as usize], fast) {
                *payload = if neg {
                    0i64.wrapping_sub(iv as i64) as u64
                } else {
                    iv
                };
                *at = j;
                return (INLINE_INT << 3u64) | TAG_INLINE_SCALAR;
            }
            if s[j as usize] == b'.' && !has_u {
                return scan_keep_float_tail(s, j, neg, iv, digs, fast, at, payload);
            }
        }
    } else if vc == b't'
        && i.wrapping_add(4) <= n
        && s[i.wrapping_add(1) as usize] == b'r'
        && s[i.wrapping_add(2) as usize] == b'u'
        && s[i.wrapping_add(3) as usize] == b'e'
        && (i.wrapping_add(4) >= n || is_keep_end(s[i.wrapping_add(4) as usize], fast))
    {
        *at = i.wrapping_add(4);
        return (INLINE_TRUE << 3u64) | TAG_INLINE_SCALAR;
    } else if vc == b'f'
        && i.wrapping_add(5) <= n
        && s[i.wrapping_add(1) as usize] == b'a'
        && s[i.wrapping_add(2) as usize] == b'l'
        && s[i.wrapping_add(3) as usize] == b's'
        && s[i.wrapping_add(4) as usize] == b'e'
        && (i.wrapping_add(5) >= n || is_keep_end(s[i.wrapping_add(5) as usize], fast))
    {
        *at = i.wrapping_add(5);
        return (INLINE_FALSE << 3u64) | TAG_INLINE_SCALAR;
    }
    0
}

pub(crate) fn parser_key_value(
    p: &mut Parser,
    s: &[u8],
    src: &str,
    segs: &[SeekSeg],
    scan: ValueScan,
    d: &mut Doc,
) -> Result<(), Error> {
    let mut owner: NodeId = d.header_node;
    let mut depth: u64 = d.header_depth;
    let (start, mut i, n, mut last_dot, mut pfx_ok, mut stepped): (u64, u64, u64, u64, bool, bool) =
        (p.at, p.at, s.len() as u64, 0, true, false);
    if d.dot_len > 0
        && d.dot_sec == owner.raw
        && i.wrapping_add(d.dot_len) < n
        && s[i.wrapping_add(d.dot_len) as usize] == b'.'
        && bytes_eq_short(
            &s[i as usize..i.wrapping_add(d.dot_len) as usize],
            &s[d.dot_from as usize..d.dot_from.wrapping_add(d.dot_len) as usize],
        )
    {
        last_dot = i.wrapping_add(d.dot_len);
        owner = NodeId { raw: d.dot_node };
        depth = d.dot_depth;
        i = last_dot.wrapping_add(1);
        if i < n && (s[i as usize] == b' ' || s[i as usize] == b'\t') {
            pfx_ok = false;
            skip_ws_lf(&mut i, s);
        }
    }
    loop {
        let at: u64 = i;
        let key: KeyRef = if i < n && is_bare(s[i as usize]) {
            let end: u64 = scan_bare_end(s, i);
            i = end;
            KeyRef {
                from: at,
                to: end | KEY_JSON_SAFE,
            }
        } else {
            pfx_ok = false;
            scan_key_ref(&mut i, s, p.spec, &mut d.decoded, &mut d.free_decoded)?
        };
        let key_end_at: u64 = i;
        if scan_assign_ws(&mut i, s) {
            if stepped && pfx_ok && last_dot > start {
                d.dot_sec = d.header_node.raw;
                d.dot_from = start;
                d.dot_len = last_dot.wrapping_sub(start);
                d.dot_node = owner.raw;
                d.dot_depth = depth;
            }
            p.at = i;
            assignment(p, s, src, segs, depth, owner, at, key, scan, d)?;
            return Ok(());
        }
        if i >= s.len() as u64 || s[i as usize] != b'.' {
            return Err(err_at(s, i, "expected '=' after a key"));
        }
        if i != key_end_at {
            pfx_ok = false;
        }
        last_dot = i;
        depth = depth.wrapping_add(1);
        if depth > MAX_DEPTH || depth.wrapping_sub(d.header_depth) >= MAX_DEPTH {
            return Err(err_at(s, i, "a key nests deeper than 64 levels"));
        }
        owner = doc_step_dotted(d, s, segs, at, owner, key)?;
        stepped = true;
        i = i.wrapping_add(1);
        if i < n && (s[i as usize] == b' ' || s[i as usize] == b'\t') {
            pfx_ok = false;
            skip_ws_lf(&mut i, s);
        }
    }
}

#[inline]
pub fn parser_key_lexeme(p: &mut Parser, s: &[u8], quote_mode: Mode) -> Result<Lexeme, Error> {
    let n: u64 = s.len() as u64;
    let start: u64 = p.at;
    if start >= n {
        return Err(parser_bad(*p, s, "expected a key"));
    }
    let c: u8 = s[start as usize];
    if is_bare(c) {
        let i: u64 = scan_bare_end(s, start);
        p.at = i;
        Ok(Lexeme::Source { from: start, to: i })
    } else if c == b'"' || c == b'\'' {
        parser_string(p, s, false, quote_mode)
    } else {
        Err(parser_bad(*p, s, "invalid character at the start of a key"))
    }
}

#[inline]
pub(crate) fn parser_key_part(p: &mut Parser, s: &[u8]) -> Result<Lexeme, Error> {
    parser_key_lexeme(p, s, Mode::Parse)
}
