use crate::*;

pub const J_TVF_MAX_DEPTH: u64 = 256;

pub fn j_tvf_describe_rel() -> Relation {
    let mut rel = relation();
    let mut rid = result_column("rowid".to_string(), Affinity::Integer, Collation::Binary, 0);
    rid.decl = "INTEGER".to_string();
    rid.visibility = Visibility::Rowid;
    rid.has_coll = false;
    rel.cols.push(rid);
    rel.set_coll.push(None);
    rel.in_coll.push(Collation::Binary);
    let vis_names: [String; 8] = [
        "key".to_string(),
        "value".to_string(),
        "type".to_string(),
        "atom".to_string(),
        "id".to_string(),
        "parent".to_string(),
        "fullkey".to_string(),
        "path".to_string(),
    ];
    let mut i: u64 = 0;
    while i < 8 {
        let mut c = result_column(
            vis_names[i as usize].to_string(),
            Affinity::None,
            Collation::Binary,
            i + 1,
        );
        if i == 1 {
            c.is_json_tvf_val = true;
        }
        rel.cols.push(c);
        rel.set_coll.push(Some(Collation::Binary));
        rel.in_coll.push(Collation::Binary);
        i += 1;
    }
    let mut jcol = result_column("json".to_string(), Affinity::None, Collation::Binary, 9);
    jcol.visibility = Visibility::Hidden;
    rel.cols.push(jcol);
    rel.set_coll.push(Some(Collation::Binary));
    rel.in_coll.push(Collation::Binary);
    let mut rcol = result_column("root".to_string(), Affinity::None, Collation::Binary, 10);
    rcol.visibility = Visibility::Hidden;
    rel.cols.push(rcol);
    rel.set_coll.push(Some(Collation::Binary));
    rel.in_coll.push(Collation::Binary);
    rel
}

pub fn j_tvf_is_simple_key(k: &[u8]) -> bool {
    if k.is_empty() {
        return false;
    }
    let c0 = k[0];
    if !((c0 >= b'a' && c0 <= b'z') || (c0 >= b'A' && c0 <= b'Z')) {
        return false;
    }
    let mut i: u64 = 1;
    while i < k.len() as u64 {
        let c = k[i as usize];
        if !((c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z') || (c >= b'0' && c <= b'9')) {
            return false;
        }
        i += 1;
    }
    true
}

/// Remaining byte budget before allocating a TVF path buffer.
pub fn j_tvf_headroom(ctx: &JTvfContext, rel: &Relation) -> u64 {
    if rel.retained >= ctx.max_bytes {
        0
    } else {
        ctx.max_bytes - rel.retained
    }
}

/// Append `.<key>` or `."<raw>"` from the raw source spelling of an object member
/// (escaping only unescaped `"`), matching SQLite's `fullkey`/`path` for JSON and JSON5.
pub fn j_tvf_append_key(base: &[u8], inner: &[u8], headroom: u64) -> Result<Vec<u8>, Error> {
    let simple = j_tvf_is_simple_key(inner);
    let mut esc_quotes: u64 = 0;
    if !simple {
        let mut bs: u64 = 0;
        for &c in inner.iter() {
            if c == b'"' && (bs & 1) == 0 {
                esc_quotes += 1;
            }
            bs = if c == b'\\' { bs + 1 } else { 0 };
        }
    }
    let extra: u64 = (if simple { 1 } else { 3 }) + esc_quotes;
    let cap = headroom.min(MAX_RETAINED);
    if inner.len() as u64 > cap
        || base.len() as u64 > cap - inner.len() as u64
        || extra > cap - base.len() as u64 - inner.len() as u64
    {
        return Err(Error::ResourceLimit);
    }
    let mut out = Bytes::with_capacity((base.len() as u64 + inner.len() as u64 + extra) as usize);
    out.extend_from_slice(base);
    out.push(b'.');
    if simple {
        out.extend_from_slice(inner);
    } else {
        out.push(b'"');
        if esc_quotes == 0 {
            out.extend_from_slice(inner);
        } else {
            let mut bs: u64 = 0;
            for &c in inner.iter() {
                if c == b'"' && (bs & 1) == 0 {
                    out.push(b'\\');
                }
                out.push(c);
                bs = if c == b'\\' { bs + 1 } else { 0 };
            }
        }
        out.push(b'"');
    }
    Ok(out)
}

pub fn j_tvf_key_src(src: &[u8], span: StrSpan) -> &[u8] {
    let off = span.off as u64;
    let end: u64 = off + span.len as u64;
    if end <= src.len() as u64 {
        &src[off as usize..end as usize]
    } else {
        &b""[..]
    }
}

pub fn j_tvf_append_index(base: &[u8], idx: u64, headroom: u64) -> Result<Vec<u8>, Error> {
    let cap = headroom.min(MAX_RETAINED);
    if 24 > cap || base.len() as u64 > cap - 24 {
        return Err(Error::ResourceLimit);
    }
    let mut out = Bytes::with_capacity(base.len() + 24);
    out.extend_from_slice(base);
    out.push(b'[');
    push_i64_text(&mut out, idx as i64);
    out.push(b']');
    Ok(out)
}

pub fn j_tvf_owned_text(b: &[u8]) -> OwnedVal {
    OwnedVal::Text(own_bytes(b))
}

pub fn j_tvf_node_vals(
    doc: &JDoc,
    id: u64,
    tmp: &mut Bytes,
) -> Result<(OwnedVal, String, OwnedVal), Error> {
    if id >= doc.nodes.len() as u64 {
        return Err(Error::Corrupt);
    }
    match &doc.nodes[id as usize].kind {
        JKind::Null => Ok((OwnedVal::Null, "null".to_string(), OwnedVal::Null)),
        JKind::True => Ok((OwnedVal::Int(1), "true".to_string(), OwnedVal::Int(1))),
        JKind::False => Ok((OwnedVal::Int(0), "false".to_string(), OwnedVal::Int(0))),
        JKind::RawNumber(b) => {
            tmp.clear();
            let ty = if j_is_int_number(b) {
                "integer".to_string()
            } else {
                "real".to_string()
            };
            let v = j_node_number(b, tmp);
            let ov = match v {
                Val::Int(n) => OwnedVal::Int(n),
                Val::Real(f) => OwnedVal::Real(f),
                _ => OwnedVal::Null,
            };
            Ok((ov.clone(), ty.to_string(), ov))
        }
        JKind::RawString(raw) => {
            let dec = j_decode_string(raw, true);
            let ov = OwnedVal::Text(dec.clone());
            Ok((ov, "text".to_string(), OwnedVal::Text(dec)))
        }
        JKind::Array(_) => {
            tmp.clear();
            j_write(doc, id, tmp)?;
            Ok((
                OwnedVal::Text(own_bytes(tmp)),
                "array".to_string(),
                OwnedVal::Null,
            ))
        }
        JKind::Object(_) => {
            tmp.clear();
            j_write(doc, id, tmp)?;
            Ok((
                OwnedVal::Text(own_bytes(tmp)),
                "object".to_string(),
                OwnedVal::Null,
            ))
        }
    }
}

#[derive(Debug)]
pub struct JTvfContext {
    pub next_rowid: i64,
    pub need_json: bool,
    pub need_root: bool,
    pub max_bytes: u64,
    pub root_bytes: Vec<u8>,
    pub tmp: Bytes,
}

pub fn j_tvf_push_row(
    ctx: &mut JTvfContext,
    src: &[u8],
    doc: &JDoc,
    node_id: u64,
    key: OwnedVal,
    elem_id: i64,
    parent: Option<i64>,
    fullkey: &[u8],
    path: &[u8],
    rel: &mut Relation,
) -> Result<(), Error> {
    let (val, ty, atom) = j_tvf_node_vals(doc, node_id, &mut ctx.tmp)?;
    let mut vals = Vec::with_capacity(11);
    vals.push(OwnedVal::Int(ctx.next_rowid));
    ctx.next_rowid += 1;
    vals.push(key);
    vals.push(val);
    vals.push(ss_text(&ty));
    vals.push(atom);
    vals.push(OwnedVal::Int(elem_id));
    vals.push(match parent {
        Some(pid) => OwnedVal::Int(pid),
        None => OwnedVal::Null,
    });
    vals.push(j_tvf_owned_text(fullkey));
    vals.push(j_tvf_owned_text(path));
    vals.push(if ctx.need_json {
        j_tvf_owned_text(src)
    } else {
        OwnedVal::Null
    });
    vals.push(if ctx.need_root {
        j_tvf_owned_text(&ctx.root_bytes)
    } else {
        OwnedVal::Null
    });
    let mut bytes: u64 = 80;
    for v in vals.iter() {
        charge(&mut bytes, 32 + binding_bytes(v))?;
    }
    if bytes > ctx.max_bytes || rel.retained > ctx.max_bytes - bytes {
        return Err(Error::ResourceLimit);
    }
    charge(&mut rel.retained, bytes)?;
    let mut r = bare_row();
    r.vals = vals;
    r.bytes = bytes;
    rel.rows.push(r);
    Ok(())
}

pub fn j_tvf_emit_tree(
    ctx: &mut JTvfContext,
    src: &[u8],
    doc: &JDoc,
    node_id: u64,
    key: OwnedVal,
    parent: Option<i64>,
    fullkey: &[u8],
    path: &[u8],
    depth: u64,
    rel: &mut Relation,
) -> Result<(), Error> {
    if depth >= J_TVF_MAX_DEPTH {
        return Err(Error::ResourceLimit);
    }
    let my_id = node_id as i64;
    j_tvf_push_row(
        ctx, src, doc, node_id, key, my_id, parent, fullkey, path, rel,
    )?;
    if node_id >= doc.nodes.len() as u64 {
        return Err(Error::Corrupt);
    }
    match &doc.nodes[node_id as usize].kind {
        JKind::Array(items) => {
            let mut i: u64 = 0;
            while i < items.len() as u64 {
                let child_fk = j_tvf_append_index(fullkey, i, j_tvf_headroom(ctx, rel))?;
                j_tvf_emit_tree(
                    ctx,
                    src,
                    doc,
                    items[i as usize],
                    OwnedVal::Int(i as i64),
                    Some(my_id),
                    &child_fk,
                    fullkey,
                    depth + 1,
                    rel,
                )?;
                i += 1;
            }
            Ok(())
        }
        JKind::Object(members) => {
            for m in members.iter() {
                let child_fk = j_tvf_append_key(
                    fullkey,
                    j_tvf_key_src(src, m.key_src),
                    j_tvf_headroom(ctx, rel),
                )?;
                j_tvf_emit_tree(
                    ctx,
                    src,
                    doc,
                    m.val,
                    j_tvf_owned_text(&m.key_dec),
                    Some(my_id),
                    &child_fk,
                    fullkey,
                    depth + 1,
                    rel,
                )?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub fn j_tvf_parse_digits(s: &[u8], at0: u64) -> Result<(u64, u64, bool), Error> {
    let mut i = at0;
    let mut n: u64 = 0;
    let mut over = false;
    while i < s.len() as u64 && is_digit(s[i as usize]) {
        if !over {
            let d = (s[i as usize] - b'0') as u64;
            if n > (MAX_BUFFERED_RECORD - d) / 10 {
                over = true;
                n = MAX_BUFFERED_RECORD + 1;
            } else {
                n = n * 10 + d;
            }
        }
        i += 1;
    }
    if i == at0 {
        return Err(Error::Sql(i));
    }
    Ok((n, i, over))
}

/// Walk `root_path` one step at a time against `doc`, matching SQLite 3.55.0's
/// `jsonLookupStep`: `.key` scans to the unescaped closing quote before checking
/// whether the node is an object (decoding JSON5 escapes on objects only and
/// returning empty on invalid escapes), `[...]` returns empty immediately on
/// non-arrays, from-end `[#-N` returns empty before checking `]` when `N > len`
/// (but validates `]` for `N == 0` and `N <= len`), and traversal stops on the
/// first missing step. Returns `(target_id, last_key, has_steps)`.
pub fn j_tvf_resolve_root(doc: &JDoc, s: &[u8]) -> Result<Option<(u64, OwnedVal, bool)>, Error> {
    if s.is_empty() || s[0] != b'$' {
        return Err(Error::Sql(0));
    }
    let mut cur = doc.root;
    let mut last_key: OwnedVal = OwnedVal::Null;
    let mut has_steps = false;
    let mut nsteps: u64 = 0;
    let mut i: u64 = 1;
    while i < s.len() as u64 {
        if nsteps >= 256 {
            return Err(Error::Sql(i));
        }
        if cur >= doc.nodes.len() as u64 {
            return Ok(None);
        }
        let c = s[i as usize];
        if c == b'.' {
            i += 1;
            if i >= s.len() as u64 {
                return Err(Error::Sql(i));
            }
            let is_quoted = s[i as usize] == b'"';
            let kstart = i;
            if is_quoted {
                i += 1;
                let mut closed = false;
                while i < s.len() as u64 {
                    if s[i as usize] == b'"' {
                        i += 1;
                        closed = true;
                        break;
                    }
                    if s[i as usize] == b'\\' {
                        i += 1;
                        if i >= s.len() as u64 {
                            return Err(Error::Sql(i));
                        }
                    }
                    i += 1;
                }
                if !closed {
                    return Err(Error::Sql(i));
                }
            } else {
                while i < s.len() as u64 && s[i as usize] != b'.' && s[i as usize] != b'[' {
                    i += 1;
                }
                if i == kstart {
                    return Err(Error::Sql(i));
                }
            }
            let JKind::Object(members) = &doc.nodes[cur as usize].kind else {
                return Ok(None);
            };
            let key = if is_quoted {
                let mut sp = JParse {
                    b: &s[kstart as usize..i as usize],
                    at: 0,
                    doc: JDoc {
                        nodes: Vec::new(),
                        root: 0,
                        budget_bytes: 0,
                    },
                    depth: 0,
                    json5: true,
                };
                let Ok(raw) = jp_scan_string_mode(&mut sp, false) else {
                    return Ok(None);
                };
                j_decode_string(&raw, true)
            } else {
                own_bytes(&s[kstart as usize..i as usize])
            };
            let want = until_nul(&key);
            let found = 'find_1: {
                for mi in 0..members.len() as u64 {
                    if until_nul(&members[mi as usize].key_dec) == want {
                        break 'find_1 Some((mi, members[mi as usize].val));
                    }
                }
                None
            };
            let Some((mi, nxt)) = found else {
                return Ok(None);
            };
            last_key = OwnedVal::Text(members[mi as usize].key_dec.clone());
            cur = nxt;
            has_steps = true;
            nsteps += 1;
        } else if c == b'[' {
            let JKind::Array(items) = &doc.nodes[cur as usize].kind else {
                return Ok(None);
            };
            i += 1;
            if i >= s.len() as u64 {
                return Err(Error::Sql(i));
            }
            let ix: u64 = if s[i as usize] == b'#' {
                i += 1;
                if i < s.len() as u64 && s[i as usize] == b'-' {
                    let (n, next, over) = j_tvf_parse_digits(s, i + 1)?;
                    if over || n > items.len() as u64 {
                        return Ok(None);
                    }
                    if next >= s.len() as u64 || s[next as usize] != b']' {
                        return Err(Error::Sql(next));
                    }
                    i = next + 1;
                    if n == 0 {
                        return Ok(None);
                    }
                    items.len() as u64 - n
                } else {
                    if i >= s.len() as u64 || s[i as usize] != b']' {
                        return Err(Error::Sql(i));
                    }
                    return Ok(None);
                }
            } else {
                let (n, next, over) = j_tvf_parse_digits(s, i)?;
                if next >= s.len() as u64 || s[next as usize] != b']' {
                    return Err(Error::Sql(next));
                }
                i = next + 1;
                if over || n >= items.len() as u64 {
                    return Ok(None);
                }
                n
            };
            last_key = OwnedVal::Int(ix as i64);
            cur = items[ix as usize];
            has_steps = true;
            nsteps += 1;
        } else {
            return Err(Error::Sql(i));
        }
    }
    Ok(Some((cur, last_key, has_steps)))
}

/// Return the supplied root path prefix preceding its final step (e.g. `$[#-1].x` -> `$[#-1]`),
/// preserving `[#-1]` and quoted key spellings as in SQLite 3.55.0.
pub fn j_tvf_parent_path(raw0: &[u8]) -> &[u8] {
    let s = until_nul(raw0);
    if s.len() <= 1 {
        return s;
    }
    let mut last_start: u64 = 1;
    let mut i: u64 = 1;
    while i < s.len() as u64 {
        let c = s[i as usize];
        if c == b'.' {
            last_start = i;
            i += 1;
            if i < s.len() as u64 && s[i as usize] == b'"' {
                i += 1;
                while i < s.len() as u64 {
                    if s[i as usize] == b'\\' && i + 1 < s.len() as u64 {
                        i += 2;
                        continue;
                    }
                    if s[i as usize] == b'"' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
            } else {
                while i < s.len() as u64 && s[i as usize] != b'.' && s[i as usize] != b'[' {
                    i += 1;
                }
            }
        } else if c == b'[' {
            last_start = i;
            i += 1;
            if i < s.len() as u64 && s[i as usize] == b'"' {
                i += 1;
                while i < s.len() as u64 {
                    if s[i as usize] == b'\\' && i + 1 < s.len() as u64 {
                        i += 2;
                        continue;
                    }
                    if s[i as usize] == b'"' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                if i < s.len() as u64 && s[i as usize] == b']' {
                    i += 1;
                }
            } else {
                while i < s.len() as u64 && s[i as usize] != b']' {
                    i += 1;
                }
                if i < s.len() as u64 && s[i as usize] == b']' {
                    i += 1;
                }
            }
        } else {
            i += 1;
        }
    }
    &s[..last_start as usize]
}

pub fn j_tvf_has_col(name: &str) -> bool {
    name_eq(name, "key")
        || name_eq(name, "value")
        || name_eq(name, "type")
        || name_eq(name, "atom")
        || name_eq(name, "id")
        || name_eq(name, "parent")
        || name_eq(name, "fullkey")
        || name_eq(name, "path")
        || name_eq(name, "json")
        || name_eq(name, "root")
        || is_rowid_alias(name)
}

/// Evaluate `json_each` or `json_tree` on materialized argument values (0, 1, or 2 args).
pub fn j_tvf_eval(
    kind: TvfKind,
    args: &[OwnedVal],
    need_json: bool,
    need_root: bool,
    max_bytes: u64,
) -> Result<Relation, Error> {
    let mut rel = j_tvf_describe_rel();
    if args.is_empty() {
        return Ok(rel);
    }
    if args.len() > 2 {
        return Err(Error::Sql(0));
    }
    if matches!(args[0], OwnedVal::Null) {
        return Ok(rel);
    }
    let mut json_bytes = fts_val_text_bytes(&args[0]);
    let jlen = until_nul(&json_bytes).len() as u64;
    json_bytes.truncate(jlen as usize);
    let doc = j_parse(&json_bytes)?;
    if args.len() == 2 && matches!(args[1], OwnedVal::Null) {
        return Ok(rel);
    }
    let root_bytes = if args.len() == 2 {
        let mut raw_root = fts_val_text_bytes(&args[1]);
        let rlen = until_nul(&raw_root).len() as u64;
        raw_root.truncate(rlen as usize);
        raw_root
    } else {
        own_bytes(b"$")
    };
    let Some((target, root_key, has_steps)) = j_tvf_resolve_root(&doc, &root_bytes)? else {
        return Ok(rel);
    };
    let src = &json_bytes;
    let mut ctx = JTvfContext {
        need_json,
        need_root,
        max_bytes,
        root_bytes: if need_root {
            root_bytes.clone()
        } else {
            Vec::new()
        },
        tmp: Bytes::new(),
        next_rowid: 0,
    };
    if matches!(kind, TvfKind::JsonTree) {
        let ppath = if !has_steps {
            &root_bytes
        } else {
            j_tvf_parent_path(&root_bytes)
        };
        let rkey = if !has_steps { OwnedVal::Null } else { root_key };
        j_tvf_emit_tree(
            &mut ctx,
            src,
            &doc,
            target,
            rkey,
            None,
            &root_bytes,
            ppath,
            0,
            &mut rel,
        )?;
        return Ok(rel);
    }
    // json_each
    if target >= doc.nodes.len() as u64 {
        return Err(Error::Corrupt);
    }
    let rb = &root_bytes;
    match &doc.nodes[target as usize].kind {
        JKind::Array(items) => {
            let mut i: u64 = 0;
            while i < items.len() as u64 {
                let fk = j_tvf_append_index(rb, i, j_tvf_headroom(&ctx, &rel))?;
                j_tvf_push_row(
                    &mut ctx,
                    src,
                    &doc,
                    items[i as usize],
                    OwnedVal::Int(i as i64),
                    items[i as usize] as i64,
                    None,
                    &fk,
                    rb,
                    &mut rel,
                )?;
                i += 1;
            }
        }
        JKind::Object(members) => {
            for m in members.iter() {
                let fk = j_tvf_append_key(
                    rb,
                    j_tvf_key_src(src, m.key_src),
                    j_tvf_headroom(&ctx, &rel),
                )?;
                j_tvf_push_row(
                    &mut ctx,
                    src,
                    &doc,
                    m.val,
                    j_tvf_owned_text(&m.key_dec),
                    m.val as i64,
                    None,
                    &fk,
                    rb,
                    &mut rel,
                )?;
            }
        }
        _ => {
            j_tvf_push_row(
                &mut ctx,
                src,
                &doc,
                target,
                OwnedVal::Null,
                target as i64,
                None,
                rb,
                rb,
                &mut rel,
            )?;
        }
    }
    Ok(rel)
}
