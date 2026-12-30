//! `pkg/toml/value.blood`.
use crate::*;

/// Which TOML specification version the parser validates against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spec {
    V1_0,
    V1_1,
}
rt::shown_piece!(Spec);
impl std::fmt::Display for Spec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Spec::V1_0 => f.write_str("Spec.V1_0"),
            Spec::V1_1 => f.write_str("Spec.V1_1"),
        }
    }
}

/// Which RFC 3339 shape a date-time scalar has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateKind {
    OffsetDateTime,
    LocalDateTime,
    LocalDate,
    LocalTime,
}

/// One table member, in the order the document wrote it.
#[derive(Clone, Debug)]
pub struct Entry {
    pub key: Str,
    pub value: Value,
}
impl rt::deep::Hollow for Entry {
    #[inline]
    fn hollow() -> Entry {
        Entry {
            key: rt::deep::Hollow::hollow(),
            value: rt::deep::Hollow::hollow(),
        }
    }
}

/// A TOML value. Tables and arrays own their children, so the tree is finite and bounded by the
/// parser's nesting cap.
#[derive(Debug)]
pub enum Value {
    Str(Str),
    Int(i64),
    Float(f64),
    Bool(bool),
    DateTime { raw: Str, kind: DateKind },
    Array(Vec<Value>),
    Table(Vec<Entry>),
}
impl rt::deep::Hollow for Value {
    #[inline]
    fn hollow() -> Value {
        Value::Str(rt::deep::Hollow::hollow())
    }
}
impl rt::deep::Deep for Value {
    #[inline]
    fn has_children(&self) -> bool {
        match self {
            Value::Array(y0_0) => !y0_0.is_empty(),
            Value::Table(y0_0) => !y0_0.is_empty(),
            _ => false,
        }
    }
    fn unnest(&mut self, todo: &mut Option<Vec<Value>>) {
        match self {
            Value::Array(y0_0) => {
                rt::deep::free_list(y0_0, todo);
            }
            Value::Table(y0_0) => {
                for x1 in (*y0_0).iter_mut() {
                    rt::deep::free_one(&mut (*x1).value, todo);
                }
            }
            _ => {}
        }
    }
}
impl Drop for Value {
    #[inline]
    fn drop(&mut self) {
        if rt::deep::Deep::has_children(self) {
            rt::deep::free(self);
        }
    }
}
impl rt::deep::DeepCopy for Value {
    fn bare(&self) -> Value {
        match self {
            Value::Str(a0) => Value::Str(a0.clone()),
            Value::Int(a0) => Value::Int(*a0),
            Value::Float(a0) => Value::Float(*a0),
            Value::Bool(a0) => Value::Bool(*a0),
            Value::DateTime { raw: a0, kind: a1 } => Value::DateTime {
                raw: a0.clone(),
                kind: *a1,
            },
            Value::Array(_) => Value::Array(Vec::new()),
            Value::Table(_) => Value::Table(Vec::new()),
        }
    }
    fn copy_children<'a>(
        &'a self,
        to: &'a mut Value,
        todo: &mut Option<Vec<rt::deep::Pair<'a, Value>>>,
    ) {
        match (self, to) {
            (Value::Array(a0), Value::Array(b0)) => {
                rt::deep::copy_list(a0, b0, todo);
            }
            (Value::Table(a0), Value::Table(b0)) => {
                (*b0) = a0
                    .iter()
                    .map(|x| Entry {
                        key: x.key.clone(),
                        value: rt::deep::DeepCopy::bare(&x.value),
                    })
                    .collect();
                for (a1, b1) in a0.iter().zip(b0) {
                    rt::deep::copy_one(&a1.value, &mut b1.value, todo);
                }
            }
            _ => {}
        }
    }
}
impl Clone for Value {
    #[inline]
    fn clone(&self) -> Value {
        rt::deep::copy(self)
    }
}

/// Where a document stopped, in one-based lines and Unicode scalar columns plus a zero-based byte offset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub line: u64,
    pub col: u64,
    pub offset: u64,
    pub msg: Str,
}
rt::shown_piece!(Error);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Error {{ line: {}, col: {}, offset: {}, msg: {} }}",
            self.line, self.col, self.offset, self.msg
        )
    }
}

#[inline(always)]
pub(crate) fn table_entry_idx(entries: &Vec<Entry>, key: &str) -> Option<u64> {
    let kb = key.as_bytes();
    let klen: u64 = kb.len() as u64;
    let n: u64 = entries.len() as u64;
    if klen == 0 {
        for i in 0..n {
            let ek = entries[i as usize].key.as_bytes();
            if ek.is_empty() {
                return Some(i);
            }
        }
        return None;
    }
    let k0: u8 = kb[0];
    let kl: u8 = kb[klen.wrapping_sub(1) as usize];
    for i in 0..n {
        let ek = entries[i as usize].key.as_bytes();
        if ek.len() as u64 == klen
            && ek[0] == k0
            && ek[klen.wrapping_sub(1) as usize] == kl
            && rt::bytes::eq(ek, kb)
        {
            return Some(i);
        }
    }
    None
}

impl Value {
    /// The value under `key` in a table, or `None` when this is not a table or has no such member.
    pub fn get(&self, key: &str) -> Option<Value> {
        let Value::Table(entries) = self else {
            return None;
        };
        let Some(i) = table_entry_idx(entries, key) else {
            return None;
        };
        Some(entries[i as usize].value.clone())
    }
}

impl Value {
    /// The string under `key`, when it is one.
    pub fn get_str(&self, key: &str) -> Option<Str> {
        let Value::Table(entries) = self else {
            return None;
        };
        let Some(i) = table_entry_idx(entries, key) else {
            return None;
        };
        if let Value::Str(s) = &entries[i as usize].value {
            Some(rt::owned(&s))
        } else {
            None
        }
    }
}

impl Value {
    /// The integer under `key`, when it is one.
    pub fn get_int(&self, key: &str) -> Option<i64> {
        let Value::Table(entries) = self else {
            return None;
        };
        let Some(i) = table_entry_idx(entries, key) else {
            return None;
        };
        if let Value::Int(n) = &entries[i as usize].value {
            Some(*n)
        } else {
            None
        }
    }
}

impl Value {
    /// The boolean under `key`, when it is one.
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        let Value::Table(entries) = self else {
            return None;
        };
        let Some(i) = table_entry_idx(entries, key) else {
            return None;
        };
        if let Value::Bool(b) = &entries[i as usize].value {
            Some(*b)
        } else {
            None
        }
    }
}

impl Value {
    /// The table under `key`, when it is one.
    pub fn get_table(&self, key: &str) -> Option<Value> {
        let Value::Table(entries) = self else {
            return None;
        };
        let Some(i) = table_entry_idx(entries, key) else {
            return None;
        };
        if matches!(entries[i as usize].value, Value::Table(..)) {
            Some(entries[i as usize].value.clone())
        } else {
            None
        }
    }
}

impl Value {
    /// The array under `key`, when it is one.
    pub fn get_array(&self, key: &str) -> Option<Vec<Value>> {
        let Value::Table(entries) = self else {
            return None;
        };
        let Some(i) = table_entry_idx(entries, key) else {
            return None;
        };
        if let Value::Array(items) = &entries[i as usize].value {
            Some(rt::clone_vec(items))
        } else {
            None
        }
    }
}

impl Value {
    pub fn get_float(&self, key: &str) -> Option<f64> {
        let Value::Table(entries) = self else {
            return None;
        };
        let Some(i) = table_entry_idx(entries, key) else {
            return None;
        };
        if let Value::Float(n) = &entries[i as usize].value {
            Some(*n)
        } else {
            None
        }
    }
}

impl Value {
    /// Return the exact source spelling alongside its RFC 3339 shape, except that TOML 1.1
    /// omitted seconds are normalized to `:00`.
    pub fn get_datetime(&self, key: &str) -> Option<(Str, DateKind)> {
        let Value::Table(entries) = self else {
            return None;
        };
        let Some(i) = table_entry_idx(entries, key) else {
            return None;
        };
        if let Value::DateTime { raw, kind } = &entries[i as usize].value {
            Some((rt::owned(&raw), *kind))
        } else {
            None
        }
    }
}

/// One segment of a TOML query or edit path: a table key (which also indexes an array when
/// written as a canonical unsigned decimal like `arr.0`) or an explicit bracket array index
/// (`arr[0]`, `items[-1]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathSeg {
    Key(Str),
    Index(i64),
}
rt::shown_piece!(PathSeg);
impl std::fmt::Display for PathSeg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PathSeg::Key(v0) => write!(f, "PathSeg.Key {{ name: {} }}", v0),
            PathSeg::Index(v0) => write!(f, "PathSeg.Index {{ index: {} }}", v0),
        }
    }
}

/// Parse a bracketed integer index `[0]` or `[-1]` (canonical decimal, no leading zeros or `+`).
pub(crate) fn parse_bracket_index(p: &mut Parser, path: &str) -> Result<i64, Error> {
    let bytes = path.as_bytes();
    p.at += 1; // skip '['
    parser_skip_ws(p, path.as_bytes());
    if p.at >= bytes.len() as u64 {
        return Err(parser_bad(
            *p,
            path.as_bytes(),
            "expected an array index after '['",
        ));
    }
    let neg: bool = bytes[p.at as usize] == b'-';
    if neg {
        p.at += 1;
        if p.at >= bytes.len() as u64 {
            return Err(parser_bad(
                *p,
                path.as_bytes(),
                "expected a digit after '-' in array index",
            ));
        }
    }
    let start: u64 = p.at;
    if !is_digit(bytes[p.at as usize]) {
        return Err(parser_bad(
            *p,
            path.as_bytes(),
            "expected an integer array index",
        ));
    }
    let mut mag: u64 = 0;
    if bytes[p.at as usize] == b'0' {
        p.at += 1;
        if neg {
            return Err(err_at(
                bytes,
                start - 1,
                "negative zero is not a valid array index",
            ));
        }
        if p.at < bytes.len() as u64 && is_digit(bytes[p.at as usize]) {
            return Err(err_at(
                bytes,
                start,
                "array index cannot have a leading zero",
            ));
        }
    } else {
        while p.at < bytes.len() as u64 && is_digit(bytes[p.at as usize]) {
            let d: u64 = (bytes[p.at as usize] - b'0') as u64;
            if mag > 1844674407370955161 || (mag == 1844674407370955161 && d > 5) {
                return Err(err_at(bytes, start, "array index out of range"));
            }
            mag = mag * 10 + d;
            p.at += 1;
        }
    }
    let idx: i64 = if neg {
        if mag > 9223372036854775807 {
            return Err(err_at(bytes, start - 1, "array index out of range"));
        }
        0 - mag as i64
    } else {
        if mag > 9223372036854775807 {
            return Err(err_at(bytes, start, "array index out of range"));
        }
        mag as i64
    };
    parser_skip_ws(p, path.as_bytes());
    if p.at >= bytes.len() as u64 || bytes[p.at as usize] != b']' {
        return Err(parser_bad(
            *p,
            path.as_bytes(),
            "expected ']' after array index",
        ));
    }
    p.at += 1;
    Ok(idx)
}

pub(crate) fn parse_segments_inner(
    path: &str,
    spec: Spec,
) -> Result<(Vec<PathSeg>, Option<u64>), Error> {
    let mut p = Parser {
        spec,
        at: 0,
        mode: Mode::Parse,
        eol: EolMode::Lf,
    };
    let mut segs: Vec<PathSeg> = Vec::new();
    let mut first_neg: Option<u64> = None;
    let bytes = path.as_bytes();
    loop {
        parser_skip_ws(&mut p, path.as_bytes());
        // Keep signed dotted indices like `a.+0` as literal misses, not malformed paths.
        if p.at + 1 < bytes.len() as u64
            && bytes[p.at as usize] == b'+'
            && is_digit(bytes[(p.at + 1) as usize])
        {
            let start = p.at;
            p.at += 1;
            while p.at < bytes.len() as u64 && is_digit(bytes[p.at as usize]) {
                p.at += 1;
            }
            segs.push_grown(PathSeg::Key(Str::from(
                &path[start as usize..p.at as usize],
            )));
        } else {
            segs.push_grown(PathSeg::Key(Lexeme::own(
                parser_key_part(&mut p, path.as_bytes())?,
                path.as_bytes(),
            )?));
        }
        if segs.len() as u64 > MAX_DEPTH + 1 {
            return Err(parser_bad(p, path.as_bytes(), "path is too deep"));
        }
        loop {
            parser_skip_ws(&mut p, path.as_bytes());
            if p.at < bytes.len() as u64 && bytes[p.at as usize] == b'[' {
                let bracket_at: u64 = p.at;
                let idx: i64 = parse_bracket_index(&mut p, path)?;
                if idx < 0 && matches!(first_neg, None) {
                    first_neg = Some(bracket_at);
                }
                segs.push_grown(PathSeg::Index(idx));
                if segs.len() as u64 > MAX_DEPTH + 1 {
                    return Err(parser_bad(p, path.as_bytes(), "path is too deep"));
                }
                continue;
            }
            break;
        }
        if p.at == bytes.len() as u64 {
            return Ok((segs, first_neg));
        }
        if bytes[p.at as usize] != b'.' {
            return Err(parser_bad(
                p,
                path.as_bytes(),
                "expected '.' between path segments",
            ));
        }
        p.at += 1;
    }
}

/// Decode a query or edit path under `spec`, supporting dotted keys (`a.b.c`), TOML-quoted keys
/// (`"a.b".x`, `'lit'.0`, `""`), and bracket array indices (`arr[0].name`, `items[-1]`).
pub fn parse_segments_with(path: &str, spec: Spec) -> Result<Vec<PathSeg>, Error> {
    let (segs, _) = parse_segments_inner(path, spec)?;
    Ok(segs)
}

/// Decode a query or edit path under TOML 1.1.
pub fn parse_segments(path: &str) -> Result<Vec<PathSeg>, Error> {
    parse_segments_with(path, Spec::V1_1)
}

/// Resolve a signed array index (supporting negative indices from the end) against `len`.
pub fn resolve_array_index(index: i64, len: u64) -> Option<u64> {
    if index >= 0 {
        let u: u64 = index as u64;
        if u < len { Some(u) } else { None }
    } else {
        if index == i64::MIN {
            return None;
        }
        let mag: u64 = (0 - index) as u64;
        if mag <= len { Some(len - mag) } else { None }
    }
}

/// Decode a dotted query under `spec`, including TOML escapes, literal and empty keys, and
/// non-negative bracket indices (`arr[0]`). Array indices are interpreted at lookup time, so `01`
/// remains a valid table key.
pub fn parse_path_with(path: &str, spec: Spec) -> Result<Vec<Str>, Error> {
    let (segs, first_neg) = parse_segments_inner(path, spec)?;
    if let Some(at) = first_neg {
        return Err(err_at(
            path.as_bytes(),
            at,
            "negative bracket index requires parse_segments",
        ));
    }
    let mut parts: Vec<Str> = Vec::with_capacity(segs.len());
    for seg in segs {
        match seg {
            PathSeg::Key(name) => parts.push_grown(name),
            PathSeg::Index(index) => {
                let mut s: Str = Str::new();
                rt::text::push_u64(&mut s, index as u64);
                parts.push_grown(s);
            }
        }
    }
    Ok(parts)
}

/// Decode a dotted query once under TOML 1.1, including TOML escapes, literal and empty keys.
pub fn parse_path(path: &str) -> Result<Vec<Str>, Error> {
    parse_path_with(path, Spec::V1_1)
}

pub(crate) fn array_index(key: &str) -> Option<u64> {
    if key.is_empty()
        || !is_digit(key.as_bytes()[0])
        || (key.len() > 1 && key.as_bytes()[0] == b'0')
    {
        return None;
    }
    Some(match rt::num::parse_u64(key) {
        Ok(v) => v,
        Err(_) => return None,
    })
}

pub(crate) fn step_key(mut v: Value, key: &str, idx: Option<u64>) -> Option<Value> {
    let next: Value = match &mut v {
        Value::Array(items) => {
            let mut items = rt::deep::take(items);
            let i = idx?;
            match swap_remove_at(&mut items, i) {
                Ok(v) => v,
                Err(_) => return None,
            }
        }
        Value::Table(entries) => {
            let mut entries = rt::deep::take(entries);
            let i = table_entry_idx(&entries, key)?;
            let entry: Entry = match swap_remove_at(&mut entries, i) {
                Ok(v) => v,
                Err(_) => return None,
            };
            entry.value
        }
        _ => return None,
    };
    Some(next)
}

pub(crate) fn step_index(mut v: Value, idx: i64) -> Option<Value> {
    let next: Value = match &mut v {
        Value::Array(items) => {
            let mut items = rt::deep::take(items);
            let i = resolve_array_index(idx, items.len() as u64)?;
            match swap_remove_at(&mut items, i) {
                Ok(v) => v,
                Err(_) => return None,
            }
        }
        _ => return None,
    };
    Some(next)
}

impl Value {
    /// Consume a document and return just the chosen subtree, supporting both dotted keys and
    /// explicit bracket indices (including negative indices like `items[-1]`).
    pub fn select_segments(mut self, segs: &[PathSeg]) -> Option<Value> {
        for seg in segs.iter() {
            self = match seg {
                PathSeg::Key(key) => step_key(self, key, array_index(key))?,
                PathSeg::Index(idx) => step_index(self, *idx)?,
            };
        }
        Some(self)
    }
}

impl Value {
    /// Consume a document and return just the chosen subtree, with no deep copies.
    /// Array indices are zero-based canonical unsigned decimals; a numeric table
    /// key is always literal. An empty list selects the whole document.
    pub fn select(mut self, parts: &[Str]) -> Option<Value> {
        for key in parts.iter() {
            self = step_key(self, key, array_index(key))?;
        }
        Some(self)
    }
}

impl Value {
    /// Parse a dotted or bracket-indexed path and keep only the selected subtree. Malformed paths
    /// fail with coordinates in `path`; absent keys or indices return `None`.
    pub fn query(self, path: &str) -> Result<Option<Value>, Error> {
        let segs = parse_segments(path)?;
        Ok(Value::select_segments(self, &segs))
    }
}
