use crate::*;

pub fn j_find(doc: &JDoc, id: u64, steps: &[JStep], idx: u64) -> Result<Option<u64>, Error> {
    j_find_at(doc, id, steps, idx, 0)
}

pub fn j_find_at(
    doc: &JDoc,
    id: u64,
    steps: &[JStep],
    idx: u64,
    depth: u64,
) -> Result<Option<u64>, Error> {
    if depth >= 256 {
        return Err(Error::ResourceLimit);
    }
    if idx >= steps.len() as u64 {
        return Ok(Some(id));
    }
    if id >= doc.nodes.len() as u64 {
        return Ok(None);
    }
    let step = &steps[idx as usize];
    match &doc.nodes[id as usize].kind {
        JKind::Object(members) => match step {
            JStep::Key(k, _) => {
                for m in members.iter() {
                    if &m.key_dec == k {
                        return j_find_at(doc, m.val, steps, idx + 1, depth + 1);
                    }
                }
                Ok(None)
            }
            _ => Ok(None),
        },
        JKind::Array(items) => match step {
            JStep::Index(i) => {
                if *i < items.len() as u64 {
                    j_find_at(doc, items[*i as usize], steps, idx + 1, depth + 1)
                } else {
                    Ok(None)
                }
            }
            JStep::FromEnd(n) => {
                if *n <= items.len() as u64 && *n > 0 {
                    j_find_at(
                        doc,
                        items[(items.len() as u64 - *n) as usize],
                        steps,
                        idx + 1,
                        depth + 1,
                    )
                } else {
                    Ok(None)
                }
            }
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}

pub fn j_is_int_number(b: &[u8]) -> bool {
    for &c in b.iter() {
        if c == b'.' || c == b'e' || c == b'E' {
            return false;
        }
    }
    true
}

pub fn j_node_type(doc: &JDoc, id: u64) -> String {
    match &doc.nodes[id as usize].kind {
        JKind::Null => "null".to_string(),
        JKind::True => "true".to_string(),
        JKind::False => "false".to_string(),
        JKind::RawString(_) => "text".to_string(),
        JKind::RawNumber(b) => {
            if j_is_int_number(b) {
                "integer".to_string()
            } else {
                "real".to_string()
            }
        }
        JKind::Array(_) => "array".to_string(),
        JKind::Object(_) => "object".to_string(),
    }
}

pub fn j_parse_number_val(b: &[u8]) -> Val {
    let s = CompactString::from_utf8(b).unwrap_or_else(|_| "0".into());
    if j_is_int_number(b)
        && let Some(i) = parse_i64_opt(&s)
    {
        return Val::Int(i);
    }
    match parse_f64_opt(&s) {
        Some(v) => Val::Real(v),
        None => Val::Null,
    }
}

pub fn j_node_number(b: &[u8], _tmp: &mut Bytes) -> Val {
    j_parse_number_val(b)
}

pub const J_FAST_MAX_STEPS: u64 = 16;

pub const J_FAST_MAX_PATHS: u64 = 8;

pub const J_FAST_MAX_DOC: u64 = 1_048_576;

pub const J_STEP_KEY: u8 = 0;

pub const J_STEP_INDEX: u8 = 1;

pub const J_TOK_NONE: u8 = 0;

pub const J_TOK_NULL: u8 = 1;

pub const J_TOK_TRUE: u8 = 2;

pub const J_TOK_FALSE: u8 = 3;

pub const J_TOK_INT: u8 = 4;

pub const J_TOK_REAL: u8 = 5;

pub const J_TOK_STR: u8 = 6;

pub const J_TOK_CONTAINER: u8 = 7;

#[derive(Clone, Copy, Debug)]
pub struct JFastStep {
    pub kind: u8,
    pub off: u32,
    pub len: u32,
    pub index: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JScanMode {
    Validate,
    FindOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JEmitKind {
    Plain,
    Json,
}

#[derive(Clone, Copy, Debug)]
pub struct JFastMatch {
    pub kind: u8,
    pub has_esc: bool,
    pub compact: bool,
    pub start: u32,
    pub end: u32,
}

#[inline]
pub fn j_is_ws(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\n' || c == b'\r'
}

/// Skip RFC 8259 whitespace, recording `compact = false` whenever any byte is skipped.
#[inline]
pub fn j_fast_skip_ws(b: &[u8], at: &mut u64, compact: &mut bool) {
    if *at < b.len() as u64 && j_is_ws(b[*at as usize]) {
        *compact = false;
        *at += 1;
        while *at < b.len() as u64 && j_is_ws(b[*at as usize]) {
            *at += 1;
        }
    }
}

/// Scan a double-quoted string (RFC 8259 syntax; accepts raw bytes like SQLite) starting at `b[start] == '"'`.
/// Returns the byte offset immediately after the closing `"`, or `std.u64.MAX`
/// to fall back to `j_parse` (JSON5 control chars/escapes or malformed input).
pub fn j_fast_skip_str(b: &[u8], start: u64, has_esc: &mut bool) -> u64 {
    let n = b.len() as u64;
    let mut i: u64 = start.wrapping_add(1);
    while i < n {
        i = j_find_str_stop(b, i, n, 34);
        if i >= n {
            return u64::MAX;
        }
        let c = b[i as usize];
        if c == b'"' {
            return i.wrapping_add(1);
        }
        if c == b'\\' {
            *has_esc = true;
            i = i.wrapping_add(1);
            if i >= n {
                return u64::MAX;
            }
            let e = b[i as usize];
            if e == b'"'
                || e == b'\\'
                || e == b'/'
                || e == b'b'
                || e == b'f'
                || e == b'n'
                || e == b'r'
                || e == b't'
            {
                i = i.wrapping_add(1);
            } else if e == b'u' {
                if i.wrapping_add(4) >= n {
                    return u64::MAX;
                }
                if hex_digit(b[i.wrapping_add(1) as usize]) < 0
                    || hex_digit(b[i.wrapping_add(2) as usize]) < 0
                    || hex_digit(b[i.wrapping_add(3) as usize]) < 0
                    || hex_digit(b[i.wrapping_add(4) as usize]) < 0
                {
                    return u64::MAX;
                }
                i = i.wrapping_add(5);
            } else {
                return u64::MAX;
            }
        } else if c < 0x20 {
            return u64::MAX;
        } else {
            i = i.wrapping_add(1);
        }
    }
    u64::MAX
}

/// Scan a strict RFC 8259 number at `b[at]`. Returns `J_TOK_INT`, `J_TOK_REAL`, or `0` to bail.
#[inline]
pub fn j_fast_scan_num(b: &[u8], at: &mut u64) -> u8 {
    let n = b.len() as u64;
    if *at < n && b[*at as usize] == b'-' {
        *at += 1;
    }
    if *at >= n || !is_digit(b[*at as usize]) {
        return 0;
    }
    if b[*at as usize] == b'0' {
        *at += 1;
        if *at < n && is_digit(b[*at as usize]) {
            return 0;
        }
    } else {
        *at += 1;
        while *at < n && is_digit(b[*at as usize]) {
            *at += 1;
        }
    }
    let mut kind = J_TOK_INT;
    if *at < n && b[*at as usize] == b'.' {
        kind = J_TOK_REAL;
        *at += 1;
        let fs = *at;
        while *at < n && is_digit(b[*at as usize]) {
            *at += 1;
        }
        if *at == fs {
            return 0;
        }
    }
    if *at < n && (b[*at as usize] == b'e' || b[*at as usize] == b'E') {
        kind = J_TOK_REAL;
        *at += 1;
        if *at < n && (b[*at as usize] == b'+' || b[*at as usize] == b'-') {
            *at += 1;
        }
        let es = *at;
        while *at < n && is_digit(b[*at as usize]) {
            *at += 1;
        }
        if *at == es {
            return 0;
        }
    }
    kind
}

/// Skip and strictly validate one RFC 8259 value at `b[at]` (already past leading whitespace).
pub fn j_fast_skip_val(b: &[u8], at: &mut u64, depth: u64, compact: &mut bool) -> bool {
    if depth >= 256 || *at >= b.len() as u64 {
        return false;
    }
    let c = b[*at as usize];
    if c == b'"' {
        let mut esc = false;
        let end = j_fast_skip_str(b, *at, &mut esc);
        if end == u64::MAX {
            return false;
        }
        *at = end;
        return true;
    }
    if c == b'{' {
        *at += 1;
        j_fast_skip_ws(b, at, compact);
        if *at < b.len() as u64 && b[*at as usize] == b'}' {
            *at += 1;
            return true;
        }
        loop {
            j_fast_skip_ws(b, at, compact);
            if *at >= b.len() as u64 || b[*at as usize] != b'"' {
                return false;
            }
            let mut esc = false;
            let kend = j_fast_skip_str(b, *at, &mut esc);
            if kend == u64::MAX {
                return false;
            }
            *at = kend;
            j_fast_skip_ws(b, at, compact);
            if *at >= b.len() as u64 || b[*at as usize] != b':' {
                return false;
            }
            *at += 1;
            j_fast_skip_ws(b, at, compact);
            if !j_fast_skip_val(b, at, depth + 1, compact) {
                return false;
            }
            j_fast_skip_ws(b, at, compact);
            if *at >= b.len() as u64 {
                return false;
            }
            let sep = b[*at as usize];
            if sep == b',' {
                *at += 1;
                continue;
            }
            if sep == b'}' {
                *at += 1;
                return true;
            }
            return false;
        }
    }
    if c == b'[' {
        *at += 1;
        j_fast_skip_ws(b, at, compact);
        if *at < b.len() as u64 && b[*at as usize] == b']' {
            *at += 1;
            return true;
        }
        loop {
            j_fast_skip_ws(b, at, compact);
            if !j_fast_skip_val(b, at, depth + 1, compact) {
                return false;
            }
            j_fast_skip_ws(b, at, compact);
            if *at >= b.len() as u64 {
                return false;
            }
            let sep = b[*at as usize];
            if sep == b',' {
                *at += 1;
                continue;
            }
            if sep == b']' {
                *at += 1;
                return true;
            }
            return false;
        }
    }
    if c == b'-' || is_digit(c) {
        return j_fast_scan_num(b, at) != 0;
    }
    if c == b't' {
        if *at + 4 <= b.len() as u64
            && b[(*at + 1) as usize] == b'r'
            && b[(*at + 2) as usize] == b'u'
            && b[(*at + 3) as usize] == b'e'
        {
            *at += 4;
            return true;
        }
        return false;
    }
    if c == b'f' {
        if *at + 5 <= b.len() as u64
            && b[(*at + 1) as usize] == b'a'
            && b[(*at + 2) as usize] == b'l'
            && b[(*at + 3) as usize] == b's'
            && b[(*at + 4) as usize] == b'e'
        {
            *at += 5;
            return true;
        }
        return false;
    }
    if c == b'n' {
        if *at + 4 <= b.len() as u64
            && b[(*at + 1) as usize] == b'u'
            && b[(*at + 2) as usize] == b'l'
            && b[(*at + 3) as usize] == b'l'
        {
            *at += 4;
            return true;
        }
        return false;
    }
    false
}

/// Descend along the active path while strictly validating every skipped sibling
/// in `Validate` mode, or returning once the path resolves in `FindOnly` mode.
pub fn j_fast_walk(
    b: &[u8],
    path: &[u8],
    steps: [JFastStep; 16],
    nsteps: u64,
    step_idx: u64,
    depth: u64,
    mode: JScanMode,
    at: &mut u64,
    matched: &mut JFastMatch,
) -> bool {
    let validate = matches!(mode, JScanMode::Validate);
    let mut ws = true;
    if depth >= 256 || *at >= b.len() as u64 {
        return false;
    }
    if step_idx == nsteps {
        let start = *at;
        let c = b[*at as usize];
        if c == b'"' {
            let mut esc = false;
            let end = j_fast_skip_str(b, *at, &mut esc);
            if end == u64::MAX {
                return false;
            }
            *at = end;
            *matched = JFastMatch {
                kind: J_TOK_STR,
                has_esc: esc,
                compact: true,
                start: start as u32,
                end: *at as u32,
            };
        } else if c == b'-' || is_digit(c) {
            let nk = j_fast_scan_num(b, at);
            if nk == 0 {
                return false;
            }
            *matched = JFastMatch {
                kind: nk,
                has_esc: false,
                compact: true,
                start: start as u32,
                end: *at as u32,
            };
        } else if c == b't' {
            if *at + 4 > b.len() as u64
                || b[(*at + 1) as usize] != b'r'
                || b[(*at + 2) as usize] != b'u'
                || b[(*at + 3) as usize] != b'e'
            {
                return false;
            }
            *at += 4;
            *matched = JFastMatch {
                kind: J_TOK_TRUE,
                has_esc: false,
                compact: true,
                start: start as u32,
                end: *at as u32,
            };
        } else if c == b'f' {
            if *at + 5 > b.len() as u64
                || b[(*at + 1) as usize] != b'a'
                || b[(*at + 2) as usize] != b'l'
                || b[(*at + 3) as usize] != b's'
                || b[(*at + 4) as usize] != b'e'
            {
                return false;
            }
            *at += 5;
            *matched = JFastMatch {
                kind: J_TOK_FALSE,
                has_esc: false,
                compact: true,
                start: start as u32,
                end: *at as u32,
            };
        } else if c == b'n' {
            if *at + 4 > b.len() as u64
                || b[(*at + 1) as usize] != b'u'
                || b[(*at + 2) as usize] != b'l'
                || b[(*at + 3) as usize] != b'l'
            {
                return false;
            }
            *at += 4;
            *matched = JFastMatch {
                kind: J_TOK_NULL,
                has_esc: false,
                compact: true,
                start: start as u32,
                end: *at as u32,
            };
        } else if c == b'{' || c == b'[' {
            let mut sub_compact = true;
            if !j_fast_skip_val(b, at, depth, &mut sub_compact) {
                return false;
            }
            *matched = JFastMatch {
                kind: J_TOK_CONTAINER,
                has_esc: false,
                compact: sub_compact,
                start: start as u32,
                end: *at as u32,
            };
        } else {
            return false;
        }
        return true;
    }
    let step = steps[step_idx as usize];
    let c = b[*at as usize];
    if c == b'{' && step.kind == J_STEP_KEY {
        *at += 1;
        j_fast_skip_ws(b, at, &mut ws);
        if *at < b.len() as u64 && b[*at as usize] == b'}' {
            *at += 1;
            return true;
        }
        let target = &path[step.off as u64 as usize..(step.off as u64 + step.len as u64) as usize];
        let mut hit = false;
        loop {
            j_fast_skip_ws(b, at, &mut ws);
            if *at >= b.len() as u64 || b[*at as usize] != b'"' {
                return false;
            }
            let kstart: u64 = *at + 1;
            let mut kesc = false;
            let kend = j_fast_skip_str(b, *at, &mut kesc);
            if kend == u64::MAX {
                return false;
            }
            let mut is_match = false;
            if !hit {
                if kesc {
                    return false;
                }
                let klen: u64 = kend - 1 - kstart;
                if klen == target.len() as u64 && &b[kstart as usize..(kend - 1) as usize] == target
                {
                    is_match = true;
                    hit = true;
                }
            }
            *at = kend;
            j_fast_skip_ws(b, at, &mut ws);
            if *at >= b.len() as u64 || b[*at as usize] != b':' {
                return false;
            }
            *at += 1;
            j_fast_skip_ws(b, at, &mut ws);
            if is_match {
                if !j_fast_walk(
                    b,
                    path,
                    steps,
                    nsteps,
                    step_idx + 1,
                    depth + 1,
                    mode,
                    at,
                    matched,
                ) {
                    return false;
                }
                if !validate {
                    return true;
                }
            } else {
                if !j_fast_skip_val(b, at, depth + 1, &mut ws) {
                    return false;
                }
            }
            j_fast_skip_ws(b, at, &mut ws);
            if *at >= b.len() as u64 {
                return false;
            }
            let sep = b[*at as usize];
            if sep == b',' {
                *at += 1;
                continue;
            }
            if sep == b'}' {
                *at += 1;
                return true;
            }
            return false;
        }
    }
    if c == b'[' && step.kind == J_STEP_INDEX {
        *at += 1;
        j_fast_skip_ws(b, at, &mut ws);
        if *at < b.len() as u64 && b[*at as usize] == b']' {
            *at += 1;
            return true;
        }
        let mut idx: u64 = 0;
        loop {
            j_fast_skip_ws(b, at, &mut ws);
            if idx == step.index {
                if !j_fast_walk(
                    b,
                    path,
                    steps,
                    nsteps,
                    step_idx + 1,
                    depth + 1,
                    mode,
                    at,
                    matched,
                ) {
                    return false;
                }
                if !validate {
                    return true;
                }
            } else {
                if !j_fast_skip_val(b, at, depth + 1, &mut ws) {
                    return false;
                }
            }
            idx += 1;
            j_fast_skip_ws(b, at, &mut ws);
            if *at >= b.len() as u64 {
                return false;
            }
            let sep = b[*at as usize];
            if sep == b',' {
                *at += 1;
                continue;
            }
            if sep == b']' {
                *at += 1;
                return true;
            }
            return false;
        }
    }
    if !validate {
        return true;
    }
    j_fast_skip_val(b, at, depth, &mut ws)
}

pub fn j_fast_scan(
    b: &[u8],
    path: &[u8],
    steps: [JFastStep; 16],
    nsteps: u64,
    mode: JScanMode,
    matched: &mut JFastMatch,
) -> bool {
    let mut at: u64 = 0;
    let mut ws = true;
    j_fast_skip_ws(b, &mut at, &mut ws);
    if !j_fast_walk(b, path, steps, nsteps, 0, 0, mode, &mut at, matched) {
        return false;
    }
    if matches!(mode, JScanMode::FindOnly) {
        return true;
    }
    j_fast_skip_ws(b, &mut at, &mut ws);
    at == b.len() as u64
}

/// Parse a simple JSON path into `out` without allocating. Returns the step
/// count (`0..=16`), or `-1` to fall back to `j_parse_path`.
pub fn j_parse_fast_path(s: &[u8], out: &mut [JFastStep; 16]) -> i64 {
    if s.is_empty() || s[0] != b'$' {
        return -1;
    }
    let mut count: u64 = 0;
    let mut i: u64 = 1;
    while i < s.len() as u64 {
        if count >= J_FAST_MAX_STEPS {
            return -1;
        }
        let c = s[i as usize];
        if c == b'.' {
            i += 1;
            if i >= s.len() as u64 {
                return -1;
            }
            if s[i as usize] == b'"' {
                let start: u64 = i + 1;
                let mut j = start;
                while j < s.len() as u64 && s[j as usize] != b'"' {
                    let ch = s[j as usize];
                    if ch == b'\\' || ch < 0x20 {
                        return -1;
                    }
                    j += 1;
                }
                if j >= s.len() as u64 {
                    return -1;
                }
                out[count as usize] = JFastStep {
                    kind: J_STEP_KEY,
                    off: start as u32,
                    len: (j - start) as u32,
                    index: 0,
                };
                count += 1;
                i = j + 1;
            } else {
                let start = i;
                while i < s.len() as u64 && s[i as usize] != b'.' && s[i as usize] != b'[' {
                    i += 1;
                }
                if i == start {
                    return -1;
                }
                out[count as usize] = JFastStep {
                    kind: J_STEP_KEY,
                    off: start as u32,
                    len: (i - start) as u32,
                    index: 0,
                };
                count += 1;
            }
        } else if c == b'[' {
            i += 1;
            if i >= s.len() as u64 || !is_digit(s[i as usize]) {
                return -1;
            }
            let mut n: u64 = 0;
            while i < s.len() as u64 && is_digit(s[i as usize]) {
                let d = (s[i as usize] - b'0') as u64;
                if n > (MAX_BUFFERED_RECORD - d) / 10 {
                    return -1;
                }
                n = n * 10 + d;
                i += 1;
            }
            if i >= s.len() as u64 || s[i as usize] != b']' {
                return -1;
            }
            out[count as usize] = JFastStep {
                kind: J_STEP_INDEX,
                off: 0,
                len: 0,
                index: n,
            };
            count += 1;
            i += 1;
        } else {
            return -1;
        }
    }
    count as i64
}

/// Copy an already-validated strict RFC 8259 slice into `out`, stripping
/// structural whitespace outside strings while preserving escapes and numbers.
pub fn j_fast_compact_push(b: &[u8], out: &mut Bytes) -> Result<(), Error> {
    if b.len() as u64 > MAX_BUFFERED_RECORD
        || out.len() as u64 > MAX_BUFFERED_RECORD - b.len() as u64
    {
        return Err(Error::ResourceLimit);
    }
    out.reserve(b.len());
    let mut i: u64 = 0;
    while i < b.len() as u64 {
        let c = b[i as usize];
        if j_is_ws(c) {
            i += 1;
        } else if c == b'"' {
            let s = i;
            i += 1;
            while i < b.len() as u64 {
                let ch = b[i as usize];
                if ch == b'"' {
                    i += 1;
                    break;
                }
                if ch == b'\\' {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            out.extend_from_slice(&b[s as usize..i as usize]);
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(())
}

pub fn j_fast_emit_raw(
    x: Val,
    start: u64,
    end: u64,
    compact: bool,
    emit: JEmitKind,
    row: RowView<'_>,
    q: &Query,
    tmp: &mut Bytes,
) -> Result<Option<Val>, Error> {
    let as_json = matches!(emit, JEmitKind::Json);
    let len: u64 = end - start;
    if compact {
        if as_json {
            match x {
                Val::Text { off, .. } => {
                    return Ok(Some(computed_json(
                        &row.payload[(off as u64 + start) as usize..(off as u64 + end) as usize],
                        tmp,
                    )?));
                }
                Val::LitText { off, .. } => {
                    return Ok(Some(computed_json(
                        &(&q.lits)[(off as u64 + start) as usize..(off as u64 + end) as usize],
                        tmp,
                    )?));
                }
                Val::AggText { off, .. } | Val::JsonText { off, .. } => {
                    return Ok(Some(Val::JsonText {
                        off: off + start as u32,
                        len: len as u32,
                    }));
                }
                _ => return Ok(Some(Val::Null)),
            }
        }
        match x {
            Val::Text { off, .. } => {
                return Ok(Some(Val::Text {
                    off: off + start as u32,
                    len: len as u32,
                }));
            }
            Val::LitText { off, .. } => {
                return Ok(Some(Val::LitText {
                    off: off + start as u32,
                    len: len as u32,
                }));
            }
            Val::AggText { off, .. } | Val::JsonText { off, .. } => {
                return Ok(Some(Val::AggText {
                    off: off + start as u32,
                    len: len as u32,
                }));
            }
            _ => return Ok(Some(Val::Null)),
        }
    }
    match x {
        Val::Text { off, .. } => {
            if len > MAX_BUFFERED_RECORD || tmp.len() as u64 > MAX_BUFFERED_RECORD - len {
                return Ok(None);
            }
            let mark = tmp.len() as u64;
            j_fast_compact_push(
                &row.payload[(off as u64 + start) as usize..(off as u64 + end) as usize],
                tmp,
            )?;
            let out_len = (tmp.len() as u64 - mark) as u32;
            Ok(Some(if as_json {
                Val::JsonText {
                    off: mark as u32,
                    len: out_len,
                }
            } else {
                Val::AggText {
                    off: mark as u32,
                    len: out_len,
                }
            }))
        }
        Val::LitText { off, .. } => {
            if len > MAX_BUFFERED_RECORD || tmp.len() as u64 > MAX_BUFFERED_RECORD - len {
                return Ok(None);
            }
            let mark = tmp.len() as u64;
            j_fast_compact_push(
                &(&q.lits)[(off as u64 + start) as usize..(off as u64 + end) as usize],
                tmp,
            )?;
            let out_len = (tmp.len() as u64 - mark) as u32;
            Ok(Some(if as_json {
                Val::JsonText {
                    off: mark as u32,
                    len: out_len,
                }
            } else {
                Val::AggText {
                    off: mark as u32,
                    len: out_len,
                }
            }))
        }
        Val::AggText { off, .. } | Val::JsonText { off, .. } => {
            if len > MAX_BUFFERED_RECORD {
                return Ok(None);
            }
            let mut scratch = Bytes::new();
            j_fast_compact_push(
                &tmp[(off as u64 + start) as usize..(off as u64 + end) as usize],
                &mut scratch,
            )?;
            Ok(Some(if as_json {
                computed_json(&scratch, tmp)?
            } else {
                computed(&scratch, true, tmp)?
            }))
        }
        _ => Ok(Some(Val::Null)),
    }
}

pub fn j_fast_parse_int(b: &[u8]) -> Val {
    let neg = b[0] == b'-';
    let mut i: u64 = if neg { 1 } else { 0 };
    if b.len() as u64 - i <= 18 {
        let mut n: i64 = 0;
        while i < b.len() as u64 {
            n = n * 10 + (b[i as usize] - b'0') as i64;
            i += 1;
        }
        return Val::Int(if neg { -n } else { n });
    }
    j_parse_number_val(b)
}

/// Mode: 0 = `->` (raw JSON), 1 = `json_extract` (SQL scalar, JsonText container), 2 = `->>` (plain SQL).
pub fn j_fast_decode(
    x: Val,
    m: JFastMatch,
    row: RowView<'_>,
    q: &Query,
    mode: u8,
    tmp: &mut Bytes,
) -> Result<Option<Val>, Error> {
    if m.kind == J_TOK_NONE {
        return Ok(Some(Val::Null));
    }
    let start = m.start as u64;
    let end = m.end as u64;
    if mode == 0 {
        return j_fast_emit_raw(x, start, end, m.compact, JEmitKind::Json, row, q, tmp);
    }
    if m.kind == J_TOK_NULL {
        return Ok(Some(Val::Null));
    }
    if m.kind == J_TOK_TRUE {
        return Ok(Some(Val::Int(1)));
    }
    if m.kind == J_TOK_FALSE {
        return Ok(Some(Val::Int(0)));
    }
    if m.kind == J_TOK_INT {
        let src = val_bytes(x, row.buf(q, tmp));
        return Ok(Some(j_fast_parse_int(&src[start as usize..end as usize])));
    }
    if m.kind == J_TOK_REAL {
        let src = val_bytes(x, row.buf(q, tmp));
        return Ok(Some(j_parse_number_val(&src[start as usize..end as usize])));
    }
    if m.kind == J_TOK_STR {
        if !m.has_esc {
            return j_fast_emit_raw(x, start + 1, end - 1, true, JEmitKind::Plain, row, q, tmp);
        }
        let dec = j_decode_string(
            &val_bytes(x, row.buf(q, tmp))[start as usize..end as usize],
            false,
        );
        return Ok(Some(computed(&dec, true, tmp)?));
    }
    j_fast_emit_raw(
        x,
        start,
        end,
        m.compact,
        if mode == 1 {
            JEmitKind::Json
        } else {
            JEmitKind::Plain
        },
        row,
        q,
        tmp,
    )
}

/// True only when reading `e` against `row` cannot invoke a virtual generated
/// column, append to `tmp`, or fail on column metadata.
pub fn j_arg_is_pure(q: &Query, row: RowView<'_>, e: ExprId) -> bool {
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(_) | ExprKind::Rowid => true,
        ExprKind::Col(ci) => {
            if row.missing || ci == ROWID_COL || is_rowid_col(row.table, ci) {
                return true;
            }
            if ci as u64 >= row.table.cols.len() as u64 {
                return false;
            }
            if !row.values.is_empty() {
                return (ci as u64) < row.values.len() as u64;
            }
            let col = &row.table.cols[ci as usize];
            if col.generated_virtual || col.slot < 0 {
                return false;
            }
            let slot = col.slot as u64;
            if slot >= row.types.len() as u64 {
                return !dflt_short_unsupported(&col.dflt);
            }
            slot < row.offsets.len() as u64
        }
        _ => false,
    }
}

pub fn j_try_fast_extract(
    q: &Query,
    row: RowView<'_>,
    x: Val,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Option<Val>, Error> {
    if !is_text(x) || args.len() < 2 {
        return Ok(None);
    }
    let doc_len = val_bytes(x, row.buf(q, tmp)).len() as u64;
    if doc_len == 0 || doc_len > J_FAST_MAX_DOC {
        return Ok(None);
    }
    let tmp_mark = tmp.len() as u64;
    let npaths: u64 = args.len() as u64 - 1;
    if npaths == 1 {
        if !j_arg_is_pure(q, row, args[1]) {
            return Ok(None);
        }
        let pv = match arg_at(q, row, args, 1, tmp) {
            Ok(v) => v,
            Err(Error::Corrupt | Error::Unsupported) => {
                tmp.truncate(tmp_mark as usize);
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        if matches!(pv, Val::Null) || !is_text(pv) {
            tmp.truncate(tmp_mark as usize);
            return Ok(None);
        }
        let mut steps = [JFastStep {
            kind: 0,
            off: 0,
            len: 0,
            index: 0,
        }; 16];
        let mut matched = JFastMatch {
            kind: 0,
            has_esc: false,
            compact: true,
            start: 0,
            end: 0,
        };
        let mut ok = false;
        let buf = row.buf(q, tmp);
        let ps = until_nul(val_bytes(pv, buf));
        let nsteps = j_parse_fast_path(ps, &mut steps);
        if nsteps >= 0 {
            ok = j_fast_scan(
                val_bytes(x, buf),
                ps,
                steps,
                nsteps as u64,
                JScanMode::Validate,
                &mut matched,
            );
        }
        if !ok {
            tmp.truncate(tmp_mark as usize);
            return Ok(None);
        }
        match j_fast_decode(x, matched, row, q, 1, tmp)? {
            Some(v) => return Ok(Some(v)),
            None => {
                tmp.truncate(tmp_mark as usize);
                return Ok(None);
            }
        }
    }
    if npaths > J_FAST_MAX_PATHS {
        return Ok(None);
    }
    let base: u64 = match x {
        Val::Text { off, .. } => off as u64,
        Val::LitText { off, .. } => off as u64,
        _ => return Ok(None),
    };
    let mut pvals = [Val::Null; 8];
    for k in 0..npaths {
        if !j_arg_is_pure(q, row, args[(k + 1) as usize]) {
            tmp.truncate(tmp_mark as usize);
            return Ok(None);
        }
        let pv = match arg_at(q, row, args, k + 1, tmp) {
            Ok(v) => v,
            Err(Error::Corrupt | Error::Unsupported) => {
                tmp.truncate(tmp_mark as usize);
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        if matches!(pv, Val::Null) || !is_text(pv) {
            tmp.truncate(tmp_mark as usize);
            return Ok(None);
        }
        pvals[k as usize] = pv;
    }
    let mut matches = [JFastMatch {
        kind: 0,
        has_esc: false,
        compact: true,
        start: 0,
        end: 0,
    }; 8];
    let mut steps = [JFastStep {
        kind: 0,
        off: 0,
        len: 0,
        index: 0,
    }; 16];
    let buf = row.buf(q, tmp);
    let src = val_bytes(x, buf);
    for k in 0..npaths {
        let ps = until_nul(val_bytes(pvals[k as usize], buf));
        let nsteps = j_parse_fast_path(ps, &mut steps);
        if nsteps < 0 {
            tmp.truncate(tmp_mark as usize);
            return Ok(None);
        }
        let mut m = JFastMatch {
            kind: 0,
            has_esc: false,
            compact: true,
            start: 0,
            end: 0,
        };
        if !j_fast_scan(
            src,
            ps,
            steps,
            nsteps as u64,
            if k == 0 {
                JScanMode::Validate
            } else {
                JScanMode::FindOnly
            },
            &mut m,
        ) {
            tmp.truncate(tmp_mark as usize);
            return Ok(None);
        }
        matches[k as usize] = m;
    }
    let from_row = matches!(x, Val::Text { .. });
    let mark = tmp.len() as u64;
    let mut total: u64 = 2;
    for k in 0..npaths {
        if k > 0 {
            total += 1;
        }
        let add: u64 = if matches[k as usize].kind == J_TOK_NONE {
            4
        } else {
            (matches[k as usize].end - matches[k as usize].start) as u64
        };
        if add > MAX_BUFFERED_RECORD || total > MAX_BUFFERED_RECORD - add {
            tmp.truncate(tmp_mark as usize);
            return Ok(None);
        }
        total += add;
    }
    if mark > MAX_BUFFERED_RECORD - total {
        tmp.truncate(tmp_mark as usize);
        return Ok(None);
    }
    tmp.reserve(total as usize);
    tmp.push(b'[');
    for k in 0..npaths {
        if k > 0 {
            tmp.push(b',');
        }
        let m = matches[k as usize];
        if m.kind == J_TOK_NONE {
            tmp.extend_from_slice("null".as_bytes());
        } else {
            let lo: u64 = base + m.start as u64;
            let hi: u64 = base + m.end as u64;
            let slice = if from_row {
                &row.payload[lo as usize..hi as usize]
            } else {
                &(&q.lits)[lo as usize..hi as usize]
            };
            if m.compact {
                tmp.extend_from_slice(slice);
            } else {
                j_fast_compact_push(slice, tmp)?;
            }
        }
    }
    tmp.push(b']');
    Ok(Some(Val::JsonText {
        off: mark as u32,
        len: (tmp.len() as u64 - mark) as u32,
    }))
}

pub fn j_try_fast_arrow(
    q: &Query,
    row: RowView<'_>,
    op: u8,
    a: Val,
    b: Val,
    tmp: &mut Bytes,
) -> Result<Option<Val>, Error> {
    if !is_text(a) {
        return Ok(None);
    }
    let buf = row.buf(q, tmp);
    let src = val_bytes(a, buf);
    if src.is_empty() || src.len() as u64 > J_FAST_MAX_DOC {
        return Ok(None);
    }
    let mut steps = [JFastStep {
        kind: 0,
        off: 0,
        len: 0,
        index: 0,
    }; 16];
    let nsteps: u64;
    let mut path_slice: &[u8] = b"";
    if let Val::Int(i) = b {
        if i < 0 {
            return Ok(None);
        }
        steps[0] = JFastStep {
            kind: J_STEP_INDEX,
            off: 0,
            len: 0,
            index: i as u64,
        };
        nsteps = 1;
    } else if is_text(b) {
        let kb = val_bytes(b, buf);
        if kb.is_empty() {
            return Ok(None);
        }
        if kb[0] == b'$' {
            path_slice = until_nul(kb);
            let ns = j_parse_fast_path(path_slice, &mut steps);
            if ns < 0 {
                return Ok(None);
            }
            nsteps = ns as u64;
        } else if kb[0] == b'[' {
            return Ok(None);
        } else {
            for k in 0..kb.len() as u64 {
                let c = kb[k as usize];
                if c == b'\\' || c == b'"' || c == 0 {
                    return Ok(None);
                }
            }
            path_slice = kb;
            steps[0] = JFastStep {
                kind: J_STEP_KEY,
                off: 0,
                len: kb.len() as u64 as u32,
                index: 0,
            };
            nsteps = 1;
        }
    } else {
        return Ok(None);
    }
    let mut matched = JFastMatch {
        kind: 0,
        has_esc: false,
        compact: true,
        start: 0,
        end: 0,
    };
    if !j_fast_scan(
        src,
        path_slice,
        steps,
        nsteps,
        JScanMode::Validate,
        &mut matched,
    ) {
        return Ok(None);
    }
    let mode: u8 = if op == OP_ARROW2 { 2 } else { 0 };
    j_fast_decode(a, matched, row, q, mode, tmp)
}

pub fn j_node_val(doc: &JDoc, id: u64, as_json: bool, tmp: &mut Bytes) -> Result<Val, Error> {
    match &doc.nodes[id as usize].kind {
        JKind::Null => Ok(Val::Null),
        JKind::True => Ok(Val::Int(1)),
        JKind::False => Ok(Val::Int(0)),
        JKind::RawNumber(b) => Ok(j_node_number(b, tmp)),
        JKind::RawString(raw) => {
            let dec = j_decode_string(raw, false);
            computed(&dec, true, tmp)
        }
        JKind::Array(_) | JKind::Object(_) => {
            let mut out = Bytes::new();
            j_write(doc, id, &mut out)?;
            if as_json {
                computed_json(&out, tmp)
            } else {
                computed(&out, true, tmp)
            }
        }
    }
}

pub fn j_node_sql(doc: &JDoc, id: u64, tmp: &mut Bytes) -> Result<Val, Error> {
    j_node_val(doc, id, true, tmp)
}

pub fn j_node_plain(doc: &JDoc, id: u64, tmp: &mut Bytes) -> Result<Val, Error> {
    j_node_val(doc, id, false, tmp)
}

pub fn j_node_measure(doc: &JDoc, id: u64, depth: u64) -> Result<u64, Error> {
    if depth >= 256 {
        return Err(Error::ResourceLimit);
    }
    if id >= doc.nodes.len() as u64 {
        return Err(Error::Corrupt);
    }
    match &doc.nodes[id as usize].kind {
        JKind::Null => Ok(4),
        JKind::True => Ok(4),
        JKind::False => Ok(5),
        JKind::RawNumber(b) => Ok(b.len() as u64),
        JKind::RawString(b) => Ok(b.len() as u64),
        JKind::Array(items) => {
            let mut n: u64 = 2;
            for &item in items.iter() {
                let c = j_node_measure(doc, item, depth + 1)?;
                if c > MAX_BUFFERED_RECORD || n > MAX_BUFFERED_RECORD - c {
                    return Err(Error::ResourceLimit);
                }
                n += c + 1;
            }
            Ok(n)
        }
        JKind::Object(members) => {
            let mut n: u64 = 2;
            for m in members.iter() {
                let k = m.key_raw.len() as u64;
                let c = j_node_measure(doc, m.val, depth + 1)?;
                let add = k + c + 2;
                if add > MAX_BUFFERED_RECORD || n > MAX_BUFFERED_RECORD - add {
                    return Err(Error::ResourceLimit);
                }
                n += add;
            }
            Ok(n)
        }
    }
}

pub fn j_encode_bounded(s: &[u8], out: &mut Bytes) -> Result<(), Error> {
    if out.len() as u64 > MAX_BUFFERED_RECORD - 2 {
        return Err(Error::ResourceLimit);
    }
    let need = j_encoded_len(s)?;
    if need > MAX_BUFFERED_RECORD - out.len() as u64 {
        return Err(Error::ResourceLimit);
    }
    push_json_str(out, s);
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JInfSpell {
    Long,
    Short,
}
