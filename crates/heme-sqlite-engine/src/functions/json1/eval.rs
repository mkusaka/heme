use crate::*;
use std::borrow::Cow;

pub fn j_value_node(
    doc: &mut JDoc,
    v: Val,
    buf: Buf<'_>,
    inf_spell: JInfSpell,
) -> Result<u64, Error> {
    if matches!(v, Val::JsonText { .. }) {
        let sub = j_parse_arg(v, buf)?;
        return j_clone_node(doc, &sub, sub.root);
    }
    if matches!(v, Val::Null) {
        return j_doc_new(doc, JKind::Null);
    }
    if let Val::Int(i) = v {
        let mut out = Bytes::new();
        push_i64_text(&mut out, i);
        let raw = out;
        return j_doc_new(doc, JKind::RawNumber(raw));
    }
    if let Val::Real(f) = v {
        if f.is_nan() {
            return j_doc_new(doc, JKind::Null);
        }
        let mut out = Bytes::with_capacity(24);
        if f.is_infinite() && matches!(inf_spell, JInfSpell::Short) {
            out.extend_from_slice(
                (if f < 0.0 {
                    "-9e999".to_string()
                } else {
                    "9e999".to_string()
                })
                .as_bytes(),
            );
        } else {
            fmt_real_literal(f, &mut out);
        }
        let raw = out;
        return j_doc_new(doc, JKind::RawNumber(raw));
    }
    if class_rank(v) == 3 {
        return Err(Error::Sql(0));
    }
    let raw_bytes = val_bytes(v, buf);
    let enc_len = j_encoded_len(raw_bytes)?;
    j_charge(doc, j_cap_add(J_NODE_BYTES, enc_len))?;
    let mut out = Bytes::with_capacity(enc_len as usize);
    j_encode_bounded(raw_bytes, &mut out)?;
    let raw = out;
    let id = doc.nodes.len() as u64;
    doc.nodes.push(JNode {
        kind: JKind::RawString(raw),
    });
    Ok(id)
}

pub const J_NODE_BYTES: u64 = 32;

pub const J_MEMBER_BYTES: u64 = 64;

pub const J_ITEM_BYTES: u64 = 8;

pub fn j_cap_add(a: u64, b: u64) -> u64 {
    if b > MAX_BUFFERED_RECORD || a > MAX_BUFFERED_RECORD - b {
        MAX_BUFFERED_RECORD + 1
    } else {
        a + b
    }
}

pub fn j_encoded_len(s: &[u8]) -> Result<u64, Error> {
    if s.len() as u64 > MAX_BUFFERED_RECORD - 2 {
        return Err(Error::ResourceLimit);
    }
    let n = json_encoded_len(s);
    if n > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    Ok(n)
}

pub fn j_charge(doc: &mut JDoc, bytes: u64) -> Result<(), Error> {
    if bytes > MAX_BUFFERED_RECORD || doc.budget_bytes > MAX_BUFFERED_RECORD - bytes {
        return Err(Error::ResourceLimit);
    }
    doc.budget_bytes += bytes;
    Ok(())
}

pub fn j_charge_member(doc: &mut JDoc, key_raw_len: u64, key_dec_len: u64) -> Result<(), Error> {
    let n = j_cap_add(J_MEMBER_BYTES, j_cap_add(key_raw_len, key_dec_len));
    j_charge(doc, n)
}

pub fn j_kind_budget(kind: JKind) -> (u64, JKind) {
    match kind {
        JKind::Null => (J_NODE_BYTES, JKind::Null),
        JKind::True => (J_NODE_BYTES, JKind::True),
        JKind::False => (J_NODE_BYTES, JKind::False),
        JKind::RawNumber(b) => (j_cap_add(J_NODE_BYTES, b.len() as u64), JKind::RawNumber(b)),
        JKind::RawString(b) => (j_cap_add(J_NODE_BYTES, b.len() as u64), JKind::RawString(b)),
        JKind::Array(items) => {
            let bytes: u64 = if items.len() as u64 > MAX_BUFFERED_RECORD / J_ITEM_BYTES {
                MAX_BUFFERED_RECORD + 1
            } else {
                j_cap_add(J_NODE_BYTES, items.len() as u64 * J_ITEM_BYTES)
            };
            (bytes, JKind::Array(items))
        }
        JKind::Object(members) => {
            let mut n = J_NODE_BYTES;
            for i in 0..members.len() as u64 {
                n = j_cap_add(n, J_MEMBER_BYTES);
                n = j_cap_add(n, members[i as usize].key_raw.len() as u64);
                n = j_cap_add(n, members[i as usize].key_dec.len() as u64);
            }
            (n, JKind::Object(members))
        }
    }
}

pub fn j_doc_new(doc: &mut JDoc, kind: JKind) -> Result<u64, Error> {
    let (bytes, kind0) = j_kind_budget(kind);
    j_charge(doc, bytes)?;
    let id = doc.nodes.len() as u64;
    doc.nodes.push(JNode { kind: kind0 });
    Ok(id)
}

pub fn j_container_for(next: &JStep, doc: &mut JDoc) -> Result<u64, Error> {
    match next {
        JStep::Key(_, _) => j_doc_new(doc, JKind::Object(Vec::new())),
        _ => j_doc_new(doc, JKind::Array(Vec::new())),
    }
}

// Modes: 0 set, 1 insert, 2 replace, 3 remove. Returns 0 unchanged or 1 changed.
pub fn j_modify(
    doc: &mut JDoc,
    node: u64,
    steps: &[JStep],
    idx: u64,
    mode: u8,
    new_id: u64,
) -> Result<u8, Error> {
    j_modify_at(doc, node, steps, idx, mode, new_id, 0)
}

pub fn j_append_member(
    doc: &mut JDoc,
    members: &mut Vec<JMember>,
    k: &[u8],
    raw: Option<&[u8]>,
    val: u64,
) -> Result<(), Error> {
    let kr: Vec<u8> = match raw {
        Some(rb) => {
            if rb.len() as u64 > MAX_BUFFERED_RECORD {
                return Err(Error::ResourceLimit);
            }
            j_charge_member(doc, rb.len() as u64, k.len() as u64)?;
            rb.to_vec()
        }
        None => {
            let klen = j_encoded_len(k)?;
            j_charge_member(doc, klen, k.len() as u64)?;
            let mut krb = Bytes::with_capacity(klen as usize);
            j_encode_bounded(k, &mut krb)?;
            krb
        }
    };
    members.push(JMember {
        key_raw: kr,
        key_dec: k.to_vec(),
        val,
        key_src: StrSpan { off: 0, len: 0 },
    });
    Ok(())
}

pub fn j_modify_object(
    doc: &mut JDoc,
    members: &mut Vec<JMember>,
    step: &JStep,
    steps: &[JStep],
    idx: u64,
    last: bool,
    mode: u8,
    new_id: u64,
    depth: u64,
) -> Result<u8, Error> {
    let JStep::Key(k, raw) = step else {
        return Ok(0);
    };
    let raw_view = match raw {
        Some(rv) => Some(rv.as_slice()),
        None => None,
    };
    let mut hit: Option<u64> = None;
    for i in 0..members.len() as u64 {
        if &members[i as usize].key_dec == k {
            hit = Some(i);
            break;
        }
    }
    if let Some(hi) = hit {
        if last {
            if mode == 0 || mode == 2 {
                members[hi as usize].val = new_id;
                return Ok(1);
            }
            if mode == 3 {
                let _ = remove_at(members, hi).unwrap_or_else(|_| JMember {
                    key_raw: Vec::new(),
                    key_dec: Vec::new(),
                    val: 0,
                    key_src: StrSpan { off: 0, len: 0 },
                });
                return Ok(1);
            }
            return Ok(0);
        }
        return j_modify_at(
            doc,
            members[hi as usize].val,
            steps,
            idx + 1,
            mode,
            new_id,
            depth + 1,
        );
    }
    if last {
        if mode == 0 || mode == 1 {
            j_append_member(doc, members, k, raw_view, new_id)?;
            return Ok(1);
        }
        return Ok(0);
    }
    if mode == 0 || mode == 1 {
        let cid: u64 = j_container_for(&steps[(idx + 1) as usize], doc)?;
        let changed: u8 = j_modify_at(doc, cid, steps, idx + 1, mode, new_id, depth + 1)?;
        if changed == 0 {
            return Ok(0);
        }
        j_append_member(doc, members, k, raw_view, cid)?;
        return Ok(1);
    }
    Ok(0)
}

pub fn j_modify_array(
    doc: &mut JDoc,
    items: &mut Vec<u64>,
    step: &JStep,
    steps: &[JStep],
    idx: u64,
    last: bool,
    mode: u8,
    new_id: u64,
    depth: u64,
) -> Result<u8, Error> {
    let resolved = match step {
        JStep::Index(i) => Some(*i),
        JStep::End => Some(items.len() as u64),
        JStep::FromEnd(n) => {
            if *n <= items.len() as u64 {
                Some(items.len() as u64 - *n)
            } else {
                None
            }
        }
        _ => None,
    };
    let Some(ai) = resolved else {
        return Ok(0);
    };
    let n = items.len() as u64;
    if last {
        if mode == 3 {
            if ai < n {
                let _ = remove_at(items, ai).unwrap_or(0);
                return Ok(1);
            }
            return Ok(0);
        }
        if mode == 1 {
            if ai == n {
                j_charge(doc, J_ITEM_BYTES)?;
                items.push(new_id);
                return Ok(1);
            }
            return Ok(0);
        }
        if mode == 2 {
            if ai < n {
                items[ai as usize] = new_id;
                return Ok(1);
            }
            return Ok(0);
        }
        // set
        if ai < n {
            items[ai as usize] = new_id;
            return Ok(1);
        }
        if ai == n {
            j_charge(doc, J_ITEM_BYTES)?;
            items.push(new_id);
            return Ok(1);
        }
        return Ok(0);
    }
    if ai < n {
        return j_modify_at(
            doc,
            items[ai as usize],
            steps,
            idx + 1,
            mode,
            new_id,
            depth + 1,
        );
    }
    if ai == n && (mode == 0 || mode == 1) {
        let cid: u64 = j_container_for(&steps[(idx + 1) as usize], doc)?;
        let changed: u8 = j_modify_at(doc, cid, steps, idx + 1, mode, new_id, depth + 1)?;
        if changed == 0 {
            return Ok(0);
        }
        j_charge(doc, J_ITEM_BYTES)?;
        items.push(cid);
        return Ok(1);
    }
    Ok(0)
}

pub fn j_modify_at(
    doc: &mut JDoc,
    node: u64,
    steps: &[JStep],
    idx: u64,
    mode: u8,
    new_id: u64,
    depth: u64,
) -> Result<u8, Error> {
    if depth >= 256 {
        return Err(Error::ResourceLimit);
    }
    if idx >= steps.len() as u64 {
        return Ok(0);
    }
    let step = &steps[idx as usize];
    let last = idx + 1 == steps.len() as u64;
    let kind = std::mem::replace(&mut doc.nodes[node as usize].kind, JKind::Null);
    match kind {
        JKind::Object(mut members) => {
            let res = j_modify_object(
                doc,
                &mut members,
                step,
                steps,
                idx,
                last,
                mode,
                new_id,
                depth,
            );
            doc.nodes[node as usize].kind = JKind::Object(members);
            match res {
                Ok(v) => Ok(v),
                Err(e) => Err(e),
            }
        }
        JKind::Array(mut items) => {
            let res = j_modify_array(doc, &mut items, step, steps, idx, last, mode, new_id, depth);
            doc.nodes[node as usize].kind = JKind::Array(items);
            match res {
                Ok(v) => Ok(v),
                Err(e) => Err(e),
            }
        }
        other => {
            doc.nodes[node as usize].kind = other;
            Ok(0)
        }
    }
}

pub fn j_arg_owned(v: Val, buf: Buf<'_>) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    if matches!(v, Val::Null) {
        return out;
    }
    if is_num(v) {
        push_val(v, buf, &mut out);
    } else {
        out.extend_from_slice(val_bytes(v, buf));
    }
    out
}

/// The bytes `j_arg_owned` answers, borrowed where the argument already holds them.
pub fn j_arg_view<'a>(v: Val, buf: Buf<'a>) -> Cow<'a, [u8]> {
    if matches!(v, Val::Null) || is_num(v) {
        Cow::Owned(j_arg_owned(v, buf))
    } else {
        Cow::Borrowed(val_bytes(v, buf))
    }
}

pub fn j_parse_arg(v: Val, buf: Buf<'_>) -> Result<JDoc, Error> {
    j_parse(&j_arg_view(v, buf))
}

pub fn j_path_arg(v: Val, buf: Buf<'_>) -> Result<Vec<JStep>, Error> {
    j_parse_path(&j_arg_view(v, buf))
}

pub fn eval_rest_args(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    from: u64,
    tmp: &mut Bytes,
) -> Result<(), Error> {
    let mut i = from;
    while i < args.len() as u64 {
        let _ = arg_at(q, row, args, i, tmp)?;
        i += 1;
    }
    Ok(())
}

pub fn eval_json(
    q: &Query,
    row: RowView<'_>,
    f: JsonFn,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    if matches!(f, JsonFn::Json) {
        let x = arg_at(q, row, args, 0, tmp)?;
        if matches!(x, Val::Null) {
            return Ok(Val::Null);
        }
        if class_rank(x) == 3 {
            return Err(Error::Sql(0));
        }
        let buf = row.buf(q, tmp);
        let doc = j_parse_arg(x, buf)?;
        let out = j_serialize(&doc)?;
        return computed_json(&out, tmp);
    }
    if matches!(f, JsonFn::JsonValid) {
        let x = arg_at(q, row, args, 0, tmp)?;
        let mut mut_flags: i64 = 1;
        if args.len() > 1 {
            let fv = arg_at(q, row, args, 1, tmp)?;
            if matches!(fv, Val::Null) {
                return Err(Error::Sql(0));
            }
            let fbuf = row.buf(q, tmp);
            mut_flags = integer_value(fv, fbuf);
        }
        if mut_flags < 1 || mut_flags > 15 {
            return Err(Error::Sql(0));
        }
        if matches!(x, Val::Null) {
            return Ok(Val::Null);
        }
        let buf = row.buf(q, tmp);
        let src = j_arg_view(x, buf);
        if (mut_flags & 1) != 0 {
            let strict_ok = match 'try_1: {
                let _ = match j_parse_strict(&src) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(Error::Sql(..)) => false,
                Err(Error::ResourceLimit) => false,
                Err(e) => return Err(e),
            };
            if strict_ok {
                return Ok(Val::Int(1));
            }
        }
        if (mut_flags & 2) != 0 {
            let json5_ok = match 'try_2: {
                let _ = match j_parse(&src) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(Error::Sql(..)) => false,
                Err(Error::ResourceLimit) => false,
                Err(e) => return Err(e),
            };
            if json5_ok {
                return Ok(Val::Int(1));
            }
        }
        return Ok(Val::Int(0));
    }
    if matches!(f, JsonFn::JsonErrorPosition) {
        let x = arg_at(q, row, args, 0, tmp)?;
        if matches!(x, Val::Null) {
            return Ok(Val::Null);
        }
        let buf = row.buf(q, tmp);
        let src = j_arg_view(x, buf);
        let result = j_parse(&src);
        match &result {
            Ok(_) => return Ok(Val::Int(0)),
            Err(Error::Sql(at)) => return Ok(Val::Int(*at as i64 + 1)),
            Err(_) => return Ok(Val::Int(1)),
        }
    }
    if matches!(f, JsonFn::JsonQuote) {
        let x = arg_at(q, row, args, 0, tmp)?;
        let buf = row.buf(q, tmp);
        let mut out = Bytes::new();
        if matches!(x, Val::Null) {
            out.extend_from_slice("null".as_bytes());
            return computed_json(&out, tmp);
        }
        if class_rank(x) == 3 {
            return Err(Error::Sql(0));
        }
        if matches!(x, Val::JsonText { .. }) {
            let raw = j_arg_owned(x, buf);
            if raw.len() as u64 > MAX_BUFFERED_RECORD {
                return Err(Error::ResourceLimit);
            }
            return computed_json(&raw, tmp);
        }
        if let Val::Int(i) = x {
            push_i64_text(&mut out, i);
            return computed_json(&out, tmp);
        }
        if let Val::Real(r) = x {
            if r.is_nan() {
                out.extend_from_slice("null".as_bytes());
            } else {
                fmt_real_literal(r, &mut out);
            }
            return computed_json(&out, tmp);
        }
        j_encode_bounded(val_bytes(x, buf), &mut out)?;
        return computed_json(&out, tmp);
    }
    if matches!(f, JsonFn::JsonArray) {
        let mut mut_doc = JDoc {
            nodes: Vec::with_capacity(args.len() + 1),
            root: 0,
            budget_bytes: 0,
        };
        let root: u64 = j_doc_new(&mut mut_doc, JKind::Array(Vec::new()))?;
        let mut items: Vec<u64> = Vec::with_capacity(args.len());
        let mut used: u64 = 2;
        let mut i: u64 = 0;
        while i < args.len() as u64 {
            let v = arg_at(q, row, args, i, tmp)?;
            let buf = row.buf(q, tmp);
            let id: u64 = j_value_node(&mut mut_doc, v, buf, JInfSpell::Long)?;
            let sz = j_node_measure(&mut_doc, id, 0)?;
            let add = sz + (if i > 0 { 1 } else { 0 });
            if add > MAX_BUFFERED_RECORD || used > MAX_BUFFERED_RECORD - add {
                return Err(Error::ResourceLimit);
            }
            used += add;
            j_charge(&mut mut_doc, J_ITEM_BYTES)?;
            items.push(id);
            i += 1;
        }
        mut_doc.nodes[root as usize].kind = JKind::Array(items);
        // `used` is the length of the text.
        let mut out = Bytes::with_capacity(used as usize);
        j_write(&mut_doc, mut_doc.root, &mut out)?;
        return computed_json(&out, tmp);
    }
    if matches!(f, JsonFn::JsonObject) {
        let mut mut_doc = JDoc {
            nodes: Vec::with_capacity(args.len() + 1),
            root: 0,
            budget_bytes: 0,
        };
        let root: u64 = j_doc_new(&mut mut_doc, JKind::Object(Vec::new()))?;
        let mut members: Vec<JMember> = Vec::with_capacity(args.len() / 2);
        let mut used: u64 = 2;
        let mut i: u64 = 0;
        while i < args.len() as u64 {
            let kv = arg_at(q, row, args, i, tmp)?;
            if matches!(kv, Val::Null) {
                return Err(Error::Sql(0));
            }
            let kbuf = row.buf(q, tmp);
            if !is_text(kv) {
                return Err(Error::Sql(0));
            }
            let kval = val_bytes(kv, kbuf);
            if kval.len() as u64 > MAX_BUFFERED_RECORD - used {
                return Err(Error::ResourceLimit);
            }
            let kbytes = j_arg_owned(kv, kbuf);
            let i2: u64 = i + 1;
            let vv = arg_at(q, row, args, i2, tmp)?;
            let vbuf = row.buf(q, tmp);
            let vid: u64 = j_value_node(&mut mut_doc, vv, vbuf, JInfSpell::Long)?;
            let klen = j_encoded_len(&kbytes)?;
            j_charge_member(&mut mut_doc, klen, kbytes.len() as u64)?;
            let mut kr = Bytes::with_capacity(klen as usize);
            j_encode_bounded(&kbytes, &mut kr)?;
            let vsz = j_node_measure(&mut_doc, vid, 0)?;
            let add = klen + vsz + 2 + (if i > 0 { 1 } else { 0 });
            if add > MAX_BUFFERED_RECORD || used > MAX_BUFFERED_RECORD - add {
                return Err(Error::ResourceLimit);
            }
            used += add;
            members.push(JMember {
                key_raw: kr,
                key_dec: kbytes,
                val: vid,
                key_src: StrSpan { off: 0, len: 0 },
            });
            i += 2;
        }
        mut_doc.nodes[root as usize].kind = JKind::Object(members);
        // `used` is the length of the text.
        let mut out = Bytes::with_capacity(used as usize);
        j_write(&mut_doc, mut_doc.root, &mut out)?;
        return computed_json(&out, tmp);
    }
    if matches!(f, JsonFn::JsonType) {
        let x = arg_at(q, row, args, 0, tmp)?;
        if matches!(x, Val::Null) {
            eval_rest_args(q, row, args, 1, tmp)?;
            return Ok(Val::Null);
        }
        let buf = row.buf(q, tmp);
        let doc = j_parse_arg(x, buf)?;
        let node = if args.len() > 1 {
            let pv = arg_at(q, row, args, 1, tmp)?;
            if matches!(pv, Val::Null) {
                return Ok(Val::Null);
            }
            let pbuf = row.buf(q, tmp);
            let steps = j_path_arg(pv, pbuf)?;
            j_find(&doc, doc.root, &steps, 0)?
        } else {
            Some(doc.root)
        };
        let Some(id) = node else {
            return Ok(Val::Null);
        };
        let mut out = Bytes::new();
        out.extend_from_slice(j_node_type(&doc, id).as_bytes());
        return computed(&out, true, tmp);
    }
    if matches!(f, JsonFn::JsonArrayLength) {
        let x = arg_at(q, row, args, 0, tmp)?;
        if matches!(x, Val::Null) {
            eval_rest_args(q, row, args, 1, tmp)?;
            return Ok(Val::Null);
        }
        let buf = row.buf(q, tmp);
        let doc = j_parse_arg(x, buf)?;
        let node = if args.len() > 1 {
            let pv = arg_at(q, row, args, 1, tmp)?;
            if matches!(pv, Val::Null) {
                return Ok(Val::Null);
            }
            let pbuf = row.buf(q, tmp);
            let steps = j_path_arg(pv, pbuf)?;
            j_find(&doc, doc.root, &steps, 0)?
        } else {
            Some(doc.root)
        };
        let Some(id) = node else {
            return Ok(Val::Null);
        };
        match &doc.nodes[id as usize].kind {
            JKind::Array(items) => return Ok(Val::Int(items.len() as u64 as i64)),
            _ => return Ok(Val::Int(0)),
        }
    }
    if matches!(f, JsonFn::JsonExtract) {
        let x = arg_at(q, row, args, 0, tmp)?;
        if matches!(x, Val::Null) {
            eval_rest_args(q, row, args, 1, tmp)?;
            return Ok(Val::Null);
        }
        if let Some(res) = j_try_fast_extract(q, row, x, args, tmp)? {
            return Ok(res);
        }
        let buf = row.buf(q, tmp);
        let doc = j_parse_arg(x, buf)?;
        let npaths: u64 = args.len() as u64 - 1;
        if npaths == 1 {
            let pv = arg_at(q, row, args, 1, tmp)?;
            if matches!(pv, Val::Null) {
                return Ok(Val::Null);
            }
            let pbuf = row.buf(q, tmp);
            let steps = j_path_arg(pv, pbuf)?;
            let Some(id) = j_find(&doc, doc.root, &steps, 0)? else {
                return Ok(Val::Null);
            };
            return j_node_sql(&doc, id, tmp);
        }
        let mut paths: Vec<Vec<JStep>> = Vec::new();
        let mut i: u64 = 1;
        while i < args.len() as u64 {
            let pv = arg_at(q, row, args, i, tmp)?;
            if matches!(pv, Val::Null) {
                eval_rest_args(q, row, args, i + 1, tmp)?;
                return Ok(Val::Null);
            }
            let pbuf = row.buf(q, tmp);
            paths.push(j_path_arg(pv, pbuf)?);
            i += 1;
        }
        let mut out = Bytes::new();
        j_out_byte(&mut out, b'[')?;
        for k in 0..paths.len() as u64 {
            if k > 0 {
                j_out_byte(&mut out, b',')?;
            }
            if let Some(id) = j_find(&doc, doc.root, &paths[k as usize], 0)? {
                j_write(&doc, id, &mut out)?;
            } else {
                j_out_str(&mut out, "null")?;
            }
        }
        j_out_byte(&mut out, b']')?;
        return computed_json(&out, tmp);
    }
    if matches!(f, JsonFn::JsonSet)
        || matches!(f, JsonFn::JsonInsert)
        || matches!(f, JsonFn::JsonReplace)
    {
        let x = arg_at(q, row, args, 0, tmp)?;
        if matches!(x, Val::Null) {
            eval_rest_args(q, row, args, 1, tmp)?;
            return Ok(Val::Null);
        }
        let buf = row.buf(q, tmp);
        let mut mut_doc = j_parse_arg(x, buf)?;
        let mode: u8 = if matches!(f, JsonFn::JsonSet) {
            0
        } else if matches!(f, JsonFn::JsonInsert) {
            1
        } else {
            2
        };
        let mut i: u64 = 1;
        while i + 1 < args.len() as u64 {
            let pv = arg_at(q, row, args, i, tmp)?;
            if matches!(pv, Val::Null) {
                let _ = arg_at(q, row, args, i + 1, tmp)?;
                i += 2;
                continue;
            }
            let pbuf = row.buf(q, tmp);
            let steps = j_path_arg(pv, pbuf)?;
            let vv = arg_at(q, row, args, i + 1, tmp)?;
            let vbuf = row.buf(q, tmp);
            let vid: u64 = j_value_node(&mut mut_doc, vv, vbuf, JInfSpell::Short)?;
            if steps.is_empty() {
                if mode == 0 || mode == 2 {
                    mut_doc.root = vid;
                }
            } else {
                let _ = {
                    let node = mut_doc.root;
                    j_modify(&mut mut_doc, node, &steps, 0, mode, vid)
                }?;
            }
            let _ = j_node_measure(&mut_doc, mut_doc.root, 0)?;
            i += 2;
        }
        let out = j_serialize(&mut_doc)?;
        return computed_json(&out, tmp);
    }
    if matches!(f, JsonFn::JsonPatch) {
        let x = arg_at(q, row, args, 0, tmp)?;
        let pv = arg_at(q, row, args, 1, tmp)?;
        if matches!(x, Val::Null) || matches!(pv, Val::Null) {
            return Ok(Val::Null);
        }
        let buf = row.buf(q, tmp);
        let mut mut_doc = j_parse_arg(x, buf)?;
        let pbuf = row.buf(q, tmp);
        let pdoc = j_parse_arg(pv, pbuf)?;
        let root: u64 = j_patch_root(&mut mut_doc, &pdoc)?;
        mut_doc.root = root;
        let out = j_serialize(&mut_doc)?;
        return computed_json(&out, tmp);
    }
    if matches!(f, JsonFn::JsonRemove) {
        let x = arg_at(q, row, args, 0, tmp)?;
        if matches!(x, Val::Null) {
            eval_rest_args(q, row, args, 1, tmp)?;
            return Ok(Val::Null);
        }
        let buf = row.buf(q, tmp);
        let mut mut_doc = j_parse_arg(x, buf)?;
        let mut i: u64 = 1;
        while i < args.len() as u64 {
            let pv = arg_at(q, row, args, i, tmp)?;
            if matches!(pv, Val::Null) {
                i += 1;
                continue;
            }
            let pbuf = row.buf(q, tmp);
            let steps = j_path_arg(pv, pbuf)?;
            if steps.is_empty() {
                eval_rest_args(q, row, args, i + 1, tmp)?;
                return Ok(Val::Null);
            }
            let _ = {
                let node = mut_doc.root;
                j_modify(&mut mut_doc, node, &steps, 0, 3, 0)
            }?;
            i += 1;
        }
        let out = j_serialize(&mut_doc)?;
        return computed_json(&out, tmp);
    }
    Ok(Val::Null)
}

/// Decode JSON/JSON5 escape sequences inside a quoted arrow shorthand label.
/// Returns `.None` on unrecognized or truncated escapes so the label simply
/// fails to match (matching SQLite's `jsonLabelCompareEscaped`).
pub fn j_decode_arrow_label(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Bytes::new();
    let mut i: u64 = 0;
    while i < b.len() as u64 {
        let c = b[i as usize];
        if c != b'\\' {
            if c == 0 {
                return Some(out);
            }
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        if i >= b.len() as u64 {
            return None;
        }
        let e = b[i as usize];
        i += 1;
        if e == b'"' {
            out.push(b'"');
        } else if e == b'\\' {
            out.push(b'\\');
        } else if e == b'/' {
            out.push(b'/');
        } else if e == b'\'' {
            out.push(b'\'');
        } else if e == b'b' {
            out.push(8);
        } else if e == b'f' {
            out.push(12);
        } else if e == b'n' {
            out.push(10);
        } else if e == b'r' {
            out.push(13);
        } else if e == b't' {
            out.push(9);
        } else if e == b'v' {
            out.push(11);
        } else if e == b'0' {
            if i < b.len() as u64 && is_digit(b[i as usize]) {
                return None;
            }
            return Some(out);
        } else if e == b'\n' {
        } else if e == b'\r' {
            if i < b.len() as u64 && b[i as usize] == b'\n' {
                i += 1;
            }
        } else if e == 0xe2
            && i + 2 <= b.len() as u64
            && b[i as usize] == 0x80
            && (b[(i + 1) as usize] == 0xa8 || b[(i + 1) as usize] == 0xa9)
        {
            i += 2;
        } else if e == b'x' {
            if i + 2 > b.len() as u64 {
                return None;
            }
            let d0 = hex_digit(b[i as usize]);
            let d1 = hex_digit(b[(i + 1) as usize]);
            if d0 < 0 || d1 < 0 {
                return None;
            }
            let cp = ((d0 << 4) | d1) as u32;
            if cp == 0 {
                return Some(out);
            }
            j_utf8_push(&mut out, cp, true);
            i += 2;
        } else if e == b'u' {
            if i + 4 > b.len() as u64 {
                return None;
            }
            let mut cp: u32 = 0;
            for k in 0..4u64 {
                let d = hex_digit(b[(i + k) as usize]);
                if d < 0 {
                    return None;
                }
                cp = (cp << 4) | d as u32;
            }
            if cp == 0 {
                return Some(out);
            }
            i += 4;
            if cp >= 0xd800
                && cp <= 0xdbff
                && i + 6 <= b.len() as u64
                && b[i as usize] == b'\\'
                && b[(i + 1) as usize] == b'u'
            {
                let mut lo: u32 = 0;
                let lo_ok = 'find_3: {
                    for k in 0..4u64 {
                        let d = hex_digit(b[(i + 2 + k) as usize]);
                        if d < 0 {
                            break 'find_3 false;
                        }
                        lo = (lo << 4) | d as u32;
                    }
                    true
                };
                if lo_ok && lo >= 0xdc00 && lo <= 0xdfff {
                    let full: u32 = 0x10000 + ((cp - 0xd800) << 10) + (lo - 0xdc00);
                    j_utf8_push(&mut out, full, true);
                    i += 6;
                } else {
                    j_utf8_push(&mut out, cp, true);
                }
            } else {
                j_utf8_push(&mut out, cp, true);
            }
        } else {
            return None;
        }
    }
    Some(out)
}

pub fn j_parse_arrow_uint(s: &[u8], i: &mut u64) -> Result<u64, Error> {
    let start = *i;
    let mut n: u64 = 0;
    let mut over = false;
    while *i < s.len() as u64 && is_digit(s[*i as usize]) {
        if !over {
            let d = (s[*i as usize] - b'0') as u64;
            if n > (MAX_BUFFERED_RECORD - d) / 10 {
                over = true;
                n = MAX_BUFFERED_RECORD + 1;
            } else {
                n = n * 10 + d;
            }
        }
        *i += 1;
    }
    if *i == start || *i >= s.len() as u64 || s[*i as usize] != b']' {
        return Err(Error::Sql(0));
    }
    *i += 1;
    Ok(n)
}

/// Lazy SQLite-style path lookup for normalized non-`$` arrow operands
/// (`[...]`, or `."<key>"`). Validates quoted-label termination up front,
/// then parses remaining steps only as each matching container is descended.
pub fn j_arrow_lookup(
    doc: &JDoc,
    id: u64,
    s: &[u8],
    at: u64,
    depth: u64,
) -> Result<Option<u64>, Error> {
    if depth >= 256 {
        return Err(Error::ResourceLimit);
    }
    if at >= s.len() as u64 {
        return Ok(Some(id));
    }
    if id >= doc.nodes.len() as u64 {
        return Ok(None);
    }
    let c = s[at as usize];
    if c == b'.' {
        let mut i: u64 = at + 1;
        if i >= s.len() as u64 {
            return Err(Error::Sql(0));
        }
        if s[i as usize] == b'"' {
            let start: u64 = i + 1;
            let mut j = start;
            while j < s.len() as u64 && s[j as usize] != b'"' {
                if s[j as usize] == b'\\' {
                    j += 1;
                    if j >= s.len() as u64 {
                        return Err(Error::Sql(0));
                    }
                }
                j += 1;
            }
            if j >= s.len() as u64 {
                return Err(Error::Sql(0));
            }
            let next_at: u64 = j + 1;
            let found = match &doc.nodes[id as usize].kind {
                JKind::Object(members) => {
                    let Some(dec) = j_decode_arrow_label(&s[start as usize..j as usize]) else {
                        return Ok(None);
                    };
                    let want = until_nul(&dec);
                    let mut hit: Option<u64> = None;
                    for m in members.iter() {
                        if until_nul(&m.key_dec) == want {
                            hit = Some(m.val);
                            break;
                        }
                    }
                    hit
                }
                _ => None,
            };
            let Some(val) = found else {
                return Ok(None);
            };
            return j_arrow_lookup(doc, val, s, next_at, depth + 1);
        }
        let start = i;
        while i < s.len() as u64 && s[i as usize] != b'.' && s[i as usize] != b'[' {
            i += 1;
        }
        if i == start {
            return Err(Error::Sql(0));
        }
        let want = &s[start as usize..i as usize];
        let found = match &doc.nodes[id as usize].kind {
            JKind::Object(members) => {
                let mut hit: Option<u64> = None;
                for m in members.iter() {
                    if until_nul(&m.key_dec) == want {
                        hit = Some(m.val);
                        break;
                    }
                }
                hit
            }
            _ => None,
        };
        let Some(val) = found else {
            return Ok(None);
        };
        return j_arrow_lookup(doc, val, s, i, depth + 1);
    }
    if c == b'[' {
        let mut i: u64 = at + 1;
        let found = match &doc.nodes[id as usize].kind {
            JKind::Array(items) => {
                if i >= s.len() as u64 {
                    return Err(Error::Sql(0));
                }
                if s[i as usize] == b'#' {
                    i += 1;
                    if i < s.len() as u64 && s[i as usize] == b'-' {
                        i += 1;
                        let n: u64 = j_parse_arrow_uint(s, &mut i)?;
                        if n == 0 || n > items.len() as u64 {
                            None
                        } else {
                            Some(items[(items.len() as u64 - n) as usize])
                        }
                    } else if i >= s.len() as u64 || s[i as usize] != b']' {
                        return Err(Error::Sql(0));
                    } else {
                        None
                    }
                } else {
                    let n: u64 = j_parse_arrow_uint(s, &mut i)?;
                    if n >= items.len() as u64 {
                        None
                    } else {
                        Some(items[n as usize])
                    }
                }
            }
            _ => None,
        };
        let Some(val) = found else {
            return Ok(None);
        };
        return j_arrow_lookup(doc, val, s, i, depth + 1);
    }
    Err(Error::Sql(0))
}

pub fn eval_json_arrow(
    q: &Query,
    row: RowView<'_>,
    op: u8,
    a: Val,
    b: Val,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    if matches!(a, Val::Null) || matches!(b, Val::Null) {
        return Ok(Val::Null);
    }
    if let Some(res) = j_try_fast_arrow(q, row, op, a, b, tmp)? {
        return Ok(res);
    }
    let buf = row.buf(q, tmp);
    let doc = j_parse_arg(a, buf)?;
    let bbuf = row.buf(q, tmp);
    let node = if let Val::Int(i) = b {
        match &doc.nodes[doc.root as usize].kind {
            JKind::Array(items) => {
                let idx = i;
                if idx < 0 {
                    if idx != i64::MIN {
                        let mag: i64 = 0 - idx;
                        if (mag as u64) <= items.len() as u64 {
                            let at: u64 = items.len() as u64 - mag as u64;
                            Some(items[at as usize])
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else if (idx as u64) < items.len() as u64 {
                    Some(items[idx as u64 as usize])
                } else {
                    None
                }
            }
            _ => None,
        }
    } else if is_text(b) || class_rank(b) == 3 {
        let key = j_arg_owned(b, bbuf);
        let kb = until_nul(&key);
        if kb.is_empty() {
            return Err(Error::Sql(0));
        }
        if kb[0] == b'$' {
            let steps = j_parse_path(kb)?;
            j_find(&doc, doc.root, &steps, 0)?
        } else if kb.len() >= 3 && kb[0] == b'[' && kb[kb.len() - 1] == b']' {
            j_arrow_lookup(&doc, doc.root, kb, 0, 0)?
        } else {
            let mut wrapped = Vec::with_capacity(kb.len() + 3);
            wrapped.push(b'.');
            wrapped.push(b'"');
            wrapped.extend_from_slice(kb);
            wrapped.push(b'"');
            j_arrow_lookup(&doc, doc.root, &wrapped, 0, 0)?
        }
    } else if matches!(b, Val::Real(_)) {
        let mut keyb = Bytes::new();
        push_val(b, bbuf, &mut keyb);
        let kb = &keyb;
        match &doc.nodes[doc.root as usize].kind {
            JKind::Object(members) => {
                let mut found: Option<u64> = None;
                for m in members.iter() {
                    if &m.key_dec == kb {
                        found = Some(m.val);
                        break;
                    }
                }
                found
            }
            _ => None,
        }
    } else {
        let idx = integer_value(b, bbuf);
        match &doc.nodes[doc.root as usize].kind {
            JKind::Array(items) => {
                if idx >= 0 && (idx as u64) < items.len() as u64 {
                    Some(items[idx as u64 as usize])
                } else {
                    None
                }
            }
            _ => None,
        }
    };
    let Some(id) = node else {
        return Ok(Val::Null);
    };
    if op == OP_ARROW2 {
        return j_node_plain(&doc, id, tmp);
    }
    let mut out = Bytes::new();
    j_write(&doc, id, &mut out)?;
    computed_json(&out, tmp)
}
