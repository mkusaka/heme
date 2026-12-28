//! `pkg/toml/parse/value.blood`.
use crate::*;

pub const FAST_SCALAR: u8 = 0;

pub const FAST_COMPOSITE: u8 = 1;

pub const FAST_FAIL: u8 = 2;

#[inline]
pub fn matches_word(s: &[u8], at: u64, word: &[u8]) -> bool {
    at <= s.len() as u64
        && (word.len() as u64) <= s.len() as u64 - at
        && rt::bytes::eq(&s[at as usize..(at + word.len() as u64) as usize], word)
}

/// Scanner failures carry only a byte offset and reason. Only the exact
/// parser turns them into a diagnostic.
#[derive(Clone, Copy, Debug)]
pub enum ValueFault {
    DateDigit(u64),
    Hour(u64),
    TimeColon(u64),
    Minute(u64),
    FractionWithoutSeconds(u64),
    SecondsColon(u64),
    Second(u64),
    FractionDigit(u64),
    OffsetHour(u64),
    OffsetColon(u64),
    OffsetMinute(u64),
    DateDash(u64),
    Month(u64),
    Day(u64),
    LeapSecond(u64),
    Underscore(u64),
    InitialUnderscore(u64),
    Digit(u64),
    IntegerRange(u64),
    ExpectedNumber(u64),
    LeadingZero(u64),
    InvalidNumber(u64),
    DecimalPoint(u64),
    CommentControl(u64),
    InlineEnd(u64),
    InlineSeparator(u64),
    InlineLineEnd(u64),
    TrailingComma(u64),
    InlineNewline(u64),
    ExpectedValue(u64),
    Float(u64),
    ArraySeparator(u64),
    ArrayEnd(u64),
    Depth(u64),
}

impl ValueFault {
    #[cold]
    pub fn diagnostic(self, s: &[u8]) -> Error {
        match self {
            ValueFault::DateDigit(at) => {
                err_at(s, at, "expected a decimal digit in a date or time")
            }
            ValueFault::Hour(at) => err_at(s, at, "hour must be in 00..23"),
            ValueFault::TimeColon(at) => err_at(s, at, "expected ':' in a time"),
            ValueFault::Minute(at) => err_at(s, at, "minute must be in 00..59"),
            ValueFault::FractionWithoutSeconds(at) => {
                err_at(s, at, "fractional seconds require seconds")
            }
            ValueFault::SecondsColon(at) => err_at(s, at, "expected ':' before seconds"),
            ValueFault::Second(at) => err_at(s, at, "second must be in 00..60"),
            ValueFault::FractionDigit(at) => {
                err_at(s, at, "expected a digit after the decimal point")
            }
            ValueFault::OffsetHour(at) => err_at(s, at, "offset hour must be in 00..23"),
            ValueFault::OffsetColon(at) => err_at(s, at, "expected ':' in a time offset"),
            ValueFault::OffsetMinute(at) => err_at(s, at, "offset minute must be in 00..59"),
            ValueFault::DateDash(at) => err_at(s, at, "expected '-' in a date"),
            ValueFault::Month(at) => err_at(s, at, "month must be in 01..12"),
            ValueFault::Day(at) => err_at(s, at, "day is out of range for this month"),
            ValueFault::LeapSecond(at) => err_at(s, at, "a leap second must end a UTC month"),
            ValueFault::Underscore(at) => err_at(s, at, "an underscore must sit between digits"),
            ValueFault::InitialUnderscore(at) => {
                err_at(s, at, "an underscore cannot start a number")
            }
            ValueFault::Digit(at) => err_at(s, at, "expected a digit"),
            ValueFault::IntegerRange(at) => err_at(s, at, "integer out of range for i64"),
            ValueFault::ExpectedNumber(at) => err_at(s, at, "expected a number"),
            ValueFault::LeadingZero(at) => {
                err_at(s, at, "a decimal integer cannot have a leading zero")
            }
            ValueFault::InvalidNumber(at) => err_at(s, at, "invalid number"),
            ValueFault::DecimalPoint(at) => {
                err_at(s, at, "a decimal point must be followed by a digit")
            }
            ValueFault::CommentControl(at) => err_at(s, at, "control character in a comment"),
            ValueFault::InlineEnd(at) => err_at(s, at, "unterminated inline table"),
            ValueFault::InlineSeparator(at) => {
                err_at(s, at, "expected ',' or '}' in an inline table")
            }
            ValueFault::InlineLineEnd(at) => err_at(
                s,
                at,
                "inline tables must stay on one line and end with '}'",
            ),
            ValueFault::TrailingComma(at) => {
                err_at(s, at, "an inline table cannot have a trailing comma")
            }
            ValueFault::InlineNewline(at) => err_at(s, at, "inline tables must stay on one line"),
            ValueFault::ExpectedValue(at) => err_at(s, at, "expected a value"),
            ValueFault::Float(at) => err_at(s, at, "invalid float"),
            ValueFault::ArraySeparator(at) => err_at(s, at, "expected ',' or ']' in an array"),
            ValueFault::ArrayEnd(at) => err_at(s, at, "unterminated array"),
            ValueFault::Depth(at) => err_at(s, at, "value nests deeper than 64 levels"),
        }
    }
}

pub fn quoted_value(p: &mut Parser, s: &[u8]) -> Result<Lexeme, Error> {
    let multiline = is_multiline(s, p.at);
    {
        let mode = p.mode;
        parser_string(p, s, multiline, mode)
    }
}

#[inline(always)]
pub(crate) fn slice_or_decode(s: &[u8], src: &str, from: u64, to: u64) -> Result<Str, Error> {
    if src.len() == s.len() {
        Ok(Str::from(&src[from as usize..to as usize]))
    } else {
        decode_utf8(&s[from as usize..to as usize])
    }
}

#[inline]
pub(crate) fn lexeme_own_src(lex: Lexeme, s: &[u8], src: &str) -> Result<Str, Error> {
    match lex {
        Lexeme::Source { from, to } => slice_or_decode(s, src, from, to),
        Lexeme::Decoded(text) => Ok(text),
    }
}

/// Exact values share scalar scanners but keep the tree and diagnostic paths
/// independent of speculative container scans.
#[inline(always)]
pub fn parser_value(p: &mut Parser, s: &[u8], depth: u64) -> Result<Value, Error> {
    parser_value_src(p, s, "", depth)
}

pub fn parser_value_src(p: &mut Parser, s: &[u8], src: &str, depth: u64) -> Result<Value, Error> {
    if depth > MAX_DEPTH {
        return Err(parser_bad(*p, s, "value nests deeper than 64 levels"));
    }
    let start = p.at;
    if start >= s.len() as u64 {
        return Err(parser_bad(*p, s, "expected a value"));
    }
    match s[start as usize] {
        b'"' => {
            let end: u64 = scan_plain_str_at(s, start);
            if end > 0 {
                p.at = end;
                Ok(Value::Str(slice_or_decode(s, src, start + 1, end - 1)?))
            } else {
                Ok(Value::Str(lexeme_own_src(quoted_value(p, s)?, s, src)?))
            }
        }
        b'\'' => {
            let end: u64 = scan_plain_lit_at(s, start);
            if end > 0 {
                p.at = end;
                Ok(Value::Str(slice_or_decode(s, src, start + 1, end - 1)?))
            } else {
                Ok(Value::Str(lexeme_own_src(quoted_value(p, s)?, s, src)?))
            }
        }
        b'[' => parser_array_exact(p, s, src, depth),
        b'{' => parser_inline_table_exact(p, s, src, depth),
        _ => {
            let token = {
                let spec = p.spec;
                scan_scalar(&mut p.at, s, spec)
            }
            .map_err(|e| e.diagnostic(s))?;
            match token {
                ScalarToken::Bool(b) => Ok(Value::Bool(b)),
                ScalarToken::Integer { value, .. } => Ok(Value::Int(value)),
                ScalarToken::Special(x) => Ok(Value::Float(x)),
                ScalarToken::Decimal(underscores) => {
                    if matches!(p.mode, Mode::Check) {
                        return Ok(Value::Float(0.0));
                    }
                    let x = scan_float_value(s, start, p.at, underscores)
                        .map_err(|e| e.diagnostic(s))?;
                    Ok(Value::Float(x))
                }
                ScalarToken::Time { kind, insert_at } => {
                    let raw = capture_time_src(s, src, start, p.at, insert_at, p.mode)?;
                    Ok(Value::DateTime { raw, kind })
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ArraySink {
    Tree,
    Skip,
    Index(u64),
    Last,
}

pub fn select_value_seek(mut v: Value, segs: &[SeekSeg]) -> Option<Value> {
    for seg in segs.iter() {
        v = match seg {
            SeekSeg::Key { name, index } => step_key(
                v,
                name,
                if *index >= 0 {
                    Some(*index as u64)
                } else {
                    None
                },
            )?,
            SeekSeg::Index(index) => step_index(v, *index)?,
        };
    }
    Some(v)
}

pub fn select_closed(
    p: &mut Parser,
    s: &[u8],
    depth: u64,
    segs: &[SeekSeg],
) -> Result<(u64, Option<Value>), Error> {
    if !segs.is_empty() && p.at < s.len() as u64 && s[p.at as usize] == b'[' {
        let sink: ArraySink = match &segs[0] {
            SeekSeg::Key { index, .. } => {
                if *index >= 0 {
                    ArraySink::Index(*index as u64)
                } else {
                    ArraySink::Skip
                }
            }
            SeekSeg::Index(index) => {
                if *index >= 0 {
                    ArraySink::Index(*index as u64)
                } else if *index == -1 {
                    ArraySink::Last
                } else {
                    ArraySink::Skip
                }
            }
        };
        let mut items: Vec<Value> = Vec::new();
        let mut last_start: u64 = s.len() as u64;
        array_contents_exact(p, s, "", depth, sink, &mut items, &mut last_start)?;
        if matches!(sink, ArraySink::Last) {
            if last_start >= s.len() as u64 {
                return Ok((SHAPE_COMPOSITE, None));
            }
            let mut tail_p = Parser {
                at: last_start,
                mode: Mode::Parse,
                spec: p.spec,
                eol: p.eol,
            };
            let (_, hit) = select_closed(&mut tail_p, s, depth + 1, &segs[1..segs.len()])?;
            return Ok((SHAPE_COMPOSITE, hit));
        }
        let item = match items.pop().ok_or(NotFound {}) {
            Ok(v) => v,
            Err(_) => return Ok((SHAPE_COMPOSITE, None)),
        };
        return Ok((
            SHAPE_COMPOSITE,
            select_value_seek(item, &segs[1..segs.len()]),
        ));
    }
    let value = parser_value(p, s, depth)?;
    let kind: u64 = if is_composite_val(&value) {
        SHAPE_COMPOSITE
    } else {
        SHAPE_SCALAR
    };
    Ok((kind, select_value_seek(value, segs)))
}

pub fn parser_array_exact(p: &mut Parser, s: &[u8], src: &str, depth: u64) -> Result<Value, Error> {
    let sink: ArraySink = if matches!(p.mode, Mode::Parse) {
        ArraySink::Tree
    } else {
        ArraySink::Skip
    };
    let mut items: Vec<Value> = Vec::new();
    let mut unused_last: u64 = 0;
    array_contents_exact(p, s, src, depth, sink, &mut items, &mut unused_last)?;
    Ok(Value::Array(items))
}

#[inline]
pub(crate) fn flush_arr_buf(
    src: &str,
    vals: [u64; 32],
    tags: [u64; 32],
    cnt: u64,
    exact: bool,
    items: &mut Vec<Value>,
) {
    if cnt == 0 {
        return;
    }
    buf_reserve(items, if exact { cnt } else { cnt.wrapping_add(32) });
    for k in 0u64..cnt {
        let et: u64 = tags[k as usize];
        items.push_grown(if (et & TAG_MASK) == TAG_SPAN_STR {
            Value::Str(Str::from(
                &src[vals[k as usize] as usize..(et >> 3u64) as usize],
            ))
        } else {
            inline_scalar_value(vals[k as usize], et >> 3u64)
        });
    }
}

/// Stack-buffered scan for comment-free plain-scalar arrays backed by validated `src`.
/// On `false`, any scanned items are flushed and `i` sits at `'['` or right after the last item.
pub(crate) fn scan_plain_array_tree(
    s: &[u8],
    src: &str,
    i: &mut u64,
    items: &mut Vec<Value>,
) -> bool {
    let (n, mut j, mut cnt, mut last_end): (u64, u64, u64, u64) =
        (s.len() as u64, (*i).wrapping_add(1), 0, *i);
    let (mut vals, mut tags) = ([0u64; 32], [0u64; 32]);
    while j < n && (s[j as usize] == b' ' || s[j as usize] == b'\t' || s[j as usize] == b'\n') {
        j = j.wrapping_add(1);
    }
    if j < n && s[j as usize] == b']' {
        *i = j.wrapping_add(1);
        return true;
    }
    let mut closed: bool = false;
    while j < n {
        let (mut payload, mut tag): (u64, u64) = (0, 0);
        if s[j as usize] == b'"' {
            let ve: u64 = scan_plain_str_at(s, j);
            if ve == 0 {
                break;
            }
            payload = j.wrapping_add(1);
            tag = (ve.wrapping_sub(1) << 3u64) | TAG_SPAN_STR;
            j = ve;
        } else {
            tag = scan_keep_scalar_at(s, &mut j, false, &mut payload);
            if tag == 0 {
                break;
            }
        }
        vals[cnt as usize] = payload;
        tags[cnt as usize] = tag;
        cnt = cnt.wrapping_add(1);
        last_end = j;
        if cnt == 32 {
            flush_arr_buf(src, vals, tags, 32, false, items);
            cnt = 0;
            *i = last_end;
        }
        while j < n && (s[j as usize] == b' ' || s[j as usize] == b'\t' || s[j as usize] == b'\n') {
            j = j.wrapping_add(1);
        }
        if j < n && s[j as usize] == b',' {
            j = j.wrapping_add(1);
            while j < n
                && (s[j as usize] == b' ' || s[j as usize] == b'\t' || s[j as usize] == b'\n')
            {
                j = j.wrapping_add(1);
            }
            if j < n && s[j as usize] == b']' {
                closed = true;
                break;
            }
            continue;
        }
        closed = j < n && s[j as usize] == b']';
        break;
    }
    flush_arr_buf(src, vals, tags, cnt, closed, items);
    if closed {
        *i = j.wrapping_add(1);
    } else if cnt > 0 {
        *i = last_end;
    }
    closed
}

pub fn array_contents_exact(
    p: &mut Parser,
    s: &[u8],
    src: &str,
    depth: u64,
    sink: ArraySink,
    items: &mut Vec<Value>,
    last_start: &mut u64,
) -> Result<(), Error> {
    if depth >= MAX_DEPTH {
        return Err(parser_bad(*p, s, "value nests deeper than 64 levels"));
    }
    let mut i = p.at;
    let n: u64 = s.len() as u64;
    let mut index: u64 = 0;
    let has_src: bool = src.len() as u64 == n;
    if has_src && matches!(sink, ArraySink::Tree) {
        if scan_plain_array_tree(s, src, &mut i, items) {
            p.at = i;
            return Ok(());
        }
        index = items.len() as u64;
    }
    loop {
        let more = array_next(&mut i, s, index == 0).map_err(|e| e.diagnostic(s))?;
        if !more {
            break;
        }
        let keep: bool = match sink {
            ArraySink::Tree => true,
            ArraySink::Index(target) => index == target,
            ArraySink::Skip | ArraySink::Last => false,
        };
        if keep {
            if items.is_empty() && matches!(sink, ArraySink::Tree) {
                buf_reserve(items, 4);
            }
            if i < n && (s[i as usize] == b'"' || s[i as usize] == b'\'') {
                let end: u64 = if s[i as usize] == b'"' {
                    scan_plain_str_at(s, i)
                } else {
                    scan_plain_lit_at(s, i)
                };
                if end > 0 {
                    let sv: Str = if has_src {
                        Str::from(&src[i.wrapping_add(1) as usize..end.wrapping_sub(1) as usize])
                    } else {
                        decode_utf8(&s[i.wrapping_add(1) as usize..end.wrapping_sub(1) as usize])?
                    };
                    items.push_grown(Value::Str(sv));
                    i = end;
                    index = index.wrapping_add(1);
                    continue;
                }
            }
            p.at = i;
            items.push_grown(parser_value_src(p, s, src, depth.wrapping_add(1))?);
            i = p.at;
        } else {
            if matches!(sink, ArraySink::Last) {
                *last_start = i;
            }
            let mut child = Parser {
                at: i,
                mode: Mode::Check,
                spec: p.spec,
                eol: p.eol,
            };
            let _ = parser_value_src(&mut child, s, src, depth.wrapping_add(1))?;
            i = child.at;
        }
        index = index.wrapping_add(1);
    }
    p.at = i;
    Ok(())
}

pub(crate) fn parser_inline_table_rest(
    p: &mut Parser,
    s: &[u8],
    src: &str,
    at: u64,
    d: &mut Doc,
) -> Result<Value, Error> {
    p.at = at;
    loop {
        parser_key_value(p, s, src, &[], ValueScan::Exact, d)?;
        if inline_sep_exact(p, s)? {
            break;
        }
    }
    if !matches!(d.nodes[ROOT.raw as usize].focus, Focus::Keep) {
        return Ok(Value::Table(Vec::new()));
    }
    if src.len() == s.len() {
        Ok(materialize_node_str(d, src, ROOT))
    } else {
        materialize_node(d, s, ROOT)
    }
}

/// Exact inline table parser (handles `Mode.Parse`, spills, and exact diagnostics).
pub(crate) fn parser_inline_table_exact(
    p: &mut Parser,
    s: &[u8],
    src: &str,
    depth: u64,
) -> Result<Value, Error> {
    let more = {
        let spec = p.spec;
        inline_start(&mut p.at, s, depth, spec)
    }
    .map_err(|e| e.diagnostic(s))?;
    if !more {
        return Ok(Value::Table(Vec::new()));
    }
    let n: u64 = s.len() as u64;
    if matches!(p.mode, Mode::Check) {
        let i = p.at;
        let mut d = doc_with_hint(0, Focus::Skip, Focus::Keep);
        d.header_depth = depth.wrapping_add(1);
        return parser_inline_table_rest(p, s, src, i, &mut d);
    }
    let has_src: bool = src.len() as u64 == n;
    let mut entries: Vec<Entry> = Vec::with_capacity(4);
    loop {
        if p.at >= n {
            return Err(parser_bad(*p, s, "unterminated inline table"));
        }
        let at: u64 = p.at;
        let k0: Str = if is_bare(s[at as usize]) {
            let kend: u64 = scan_bare_end(s, at);
            p.at = kend;
            if has_src {
                Str::from(&src[at as usize..kend as usize])
            } else {
                decode_utf8(&s[at as usize..kend as usize])?
            }
        } else {
            lexeme_own_src(parser_key_part(p, s)?, s, src)?
        };
        let mut vi: u64 = p.at;
        let got_eq: bool = scan_assign_ws(&mut vi, s);
        p.at = vi;
        if got_eq && (entries.len() as u64) < SMALL_TABLE_LIMIT {
            let mut payload: u64 = 0;
            let packed: u64 = scan_keep_scalar_at(s, &mut vi, false, &mut payload);
            let value: Value = if packed != 0 {
                p.at = vi;
                if (packed & TAG_MASK) == TAG_SPAN_STR {
                    Value::Str(slice_or_decode(s, src, payload, packed >> 3)?)
                } else {
                    inline_scalar_value(payload, packed >> 3)
                }
            } else {
                parser_value_src(p, s, src, depth.wrapping_add(1))?
            };
            let kb = k0.as_bytes();
            for j in 0..entries.len() as u64 {
                if bytes_eq_short(entries[j as usize].key.as_bytes(), kb) {
                    return Err(err_at(s, at, "duplicate key"));
                }
            }
            entries.push_grown(Entry { key: k0, value });
            let mut si: u64 = p.at;
            if si < n && s[si as usize] == b' ' {
                si = si.wrapping_add(1);
            }
            if si < n && s[si as usize] == b',' {
                si = si.wrapping_add(1);
                if si < n && s[si as usize] == b' ' {
                    si = si.wrapping_add(1);
                }
                if si < n
                    && s[si as usize] != b'}'
                    && s[si as usize] != b'\n'
                    && s[si as usize] != b'#'
                    && s[si as usize] != b','
                    && s[si as usize] != b' '
                    && s[si as usize] != b'\t'
                {
                    p.at = si;
                    continue;
                }
            } else if si < n && s[si as usize] == b'}' {
                p.at = si.wrapping_add(1);
                return Ok(Value::Table(entries));
            }
            if inline_sep_exact(p, s)? {
                return Ok(Value::Table(entries));
            }
            continue;
        }
        let mut d = doc_with_hint(0, Focus::Keep, Focus::Keep);
        d.header_depth = depth.wrapping_add(1);
        for entry in entries {
            let didx: u64 = decoded_push(&mut d.decoded, &mut d.free_decoded, entry.key);
            let is_comp: bool = is_composite_val(&entry.value);
            let vidx: u64 = doc_push_value(&mut d, entry.value);
            let tag: u64 = if is_comp {
                TAG_CLOSED_COMPOSITE
            } else {
                TAG_CLOSED_SCALAR
            };
            append_field(
                &mut d.nodes[ROOT.raw as usize],
                s,
                &d.decoded,
                KeyRef {
                    from: didx,
                    to: KEY_DECODED,
                },
                tag,
                vidx,
            );
        }
        return parser_inline_table_rest(p, s, src, at, &mut d);
    }
}
