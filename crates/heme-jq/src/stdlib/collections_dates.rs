//! `apps/bjq/stdlib/collections_dates.blood`.
use crate::*;

// ---------------------------------------------------------------- transpose
pub(crate) fn transpose_into(
    ast: &mut Ast,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match input {
        Value::List(items) | Value::Object(JsonObj { values: items, .. }) => {
            let mut widest = 0u64;
            let mut invalid: Option<u64> = None;
            for i in 0..items.len() as u64 {
                match &items[i as usize] {
                    Value::List(row) => {
                        if row.len() as u64 > widest {
                            widest = row.len() as u64;
                        }
                    }
                    Value::Null => {}
                    other => {
                        // jq measures every row before reading the first column.
                        let mut length = Vec::new();
                        length_into(other, &mut length)?;
                        if as_f64(&length[0]) > 0.0 {
                            widest = 1;
                        }
                        if matches!(invalid, None) {
                            invalid = Some(i);
                        }
                    }
                }
            }
            if widest != 0
                && let Some(i) = invalid
            {
                fail_index_i64(&items[i as usize], 0)?;
            }
            let mut grid = Vec::new();
            for c in 0..widest {
                let mut col = Vec::new();
                buf_reserve(&mut col, items.len() as u64);
                for i in 0..items.len() as u64 {
                    if let Value::List(row) = &items[i as usize]
                        && c < row.len() as u64
                    {
                        col.push_grown(clone_value(&row[c as usize]));
                    } else {
                        col.push_grown(Value::Null);
                    }
                }
                grid.push_grown(list_of(col));
            }
            out.push_grown(guard_container_depth(ast, list_of(grid), 1)?);
            Ok(())
        }
        other => fail_iterate(other),
    }
}

// ---------------------------------------------------------------- combinations
/// A synthetic repeat count need not fit in memory (or in an integer).
/// Bound it before conversion. Literal pools are already in the input.
pub(crate) const MAX_PICKS: u64 = 65536;

pub(crate) fn combination_count(count: &Value) -> Result<u64, Fault> {
    let n = range_bound(count)?;
    if n <= 0.0 {
        return Ok(0);
    }
    if !(n <= MAX_PICKS as f64) {
        return Err(runtime(&rt::text(&[
            &"combinations count exceeds ",
            &MAX_PICKS,
        ])));
    }
    Ok(n.ceil() as u64)
}

pub(crate) fn pool_width(pool: &Value) -> Result<u64, Fault> {
    match pool {
        Value::List(items) | Value::Object(JsonObj { values: items, .. }) => Ok(items.len() as u64),
        _ => Err(runtime(&rt::text(&[
            &"Cannot iterate over ",
            &describe(pool),
        ]))),
    }
}

pub(crate) fn pool_pick(pool: &Value, pos: u64) -> Value {
    match pool {
        Value::List(items) | Value::Object(JsonObj { values: items, .. }) => {
            clone_value(&items[pos as usize])
        }
        _ => Value::Null, // width was checked before enumeration
    }
}

/// Mixed-radix counter: the last pool advances first. `combinations(n)`
/// reads the same pool at every position. The first empty pool ends the
/// product without probing later ones, and no pick consumes native stack.
pub(crate) fn combinations_limited(
    ast: &mut Ast,
    input: &Value,
    count: Option<u64>,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut width: Vec<u64> = Vec::new();
    match count {
        Some(n) => {
            if n > 0 {
                let size = pool_width(input)?;
                if size == 0 {
                    return Ok(());
                }
                for i in 0..n {
                    width.push_grown(size);
                }
            }
        }
        None => match input {
            Value::List(items) => {
                for i in 0..items.len() as u64 {
                    let size = pool_width(&items[i as usize])?;
                    if size == 0 {
                        return Ok(());
                    }
                    width.push_grown(size);
                }
            }
            _ => empty_indexable(input)?,
        },
    }
    let mut indices: Vec<u64> = Vec::with_capacity(width.len());
    for i in 0..width.len() as u64 {
        indices.push_grown(0);
    }
    while !sink_reached(sink, stop) {
        let mut row = Vec::new();
        buf_reserve(&mut row, width.len() as u64);
        if matches!(count, Some(_)) {
            for i in 0..width.len() as u64 {
                row.push_grown(pool_pick(input, indices[i as usize]));
            }
        } else if let Value::List(items) = input {
            for i in 0..width.len() as u64 {
                row.push_grown(pool_pick(&items[i as usize], indices[i as usize]));
            }
        }
        eval_pipe_owned_limited(ast, conts, at, list_of(row), stop, sink)?;
        let mut i = width.len() as u64;
        while i > 0 && indices[(i - 1) as usize] + 1 == width[(i - 1) as usize] {
            i -= 1;
            indices[i as usize] = 0;
        }
        if i == 0 {
            return Ok(());
        }
        indices[(i - 1) as usize] = indices[(i - 1) as usize] + 1;
    }
    Ok(())
}

/// `combinations` (no count) with every pick pushed onto `out`.
pub(crate) fn combinations_into(
    ast: &mut Ast,
    input: &Value,
    count: Option<u64>,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let empty: Vec<Cont> = Vec::new();
    let taken: Vec<Value> = std::mem::take(out);
    *out = Vec::new();
    let mut sink: EvalSink = sink_buf(taken);
    let failed: Option<Fault> = {
        let _layer_12 = DiscardStdio::provide();

        match 'try_11: {
            match combinations_limited(ast, input, count, &empty, 0, None, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Fault { kind, msg, path }) => Some(Fault { kind, msg, path }),
        }
    };
    *out = sink.items;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

/// jq expands the count filter through `[range(n) | $in]` before
/// computing the product, so counts (1,2) specify three positions.
pub(crate) fn total_picks(ast: &mut Ast, arg: NodeId, input: &Value) -> Result<u64, Fault> {
    let mut counts = Vec::new();
    let end_13__ = 'defer_13: {
        match eval_into(ast, arg, input, &mut counts) {
            Ok(v) => v,
            Err(e) => break 'defer_13 Err(e),
        };
        let mut n = 0u64;
        for i in 0..counts.len() as u64 {
            n += match combination_count(&counts[i as usize]) {
                Ok(v) => v,
                Err(e) => break 'defer_13 Err(e),
            };
            if n > MAX_PICKS {
                break 'defer_13 Err(runtime(&rt::text(&[
                    &"combinations count exceeds ",
                    &MAX_PICKS,
                ])));
            }
        }
        Ok(n)
    };
    drain_buf_iter(&mut counts);
    end_13__
}

pub(crate) fn combinations_by_limited(
    ast: &mut Ast,
    arg: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let n = total_picks(ast, arg, v)?;
    combinations_limited(ast, v, Some(n), conts, at, stop, sink)
}

// ---------------------------------------------------------------- bsearch
pub(crate) fn bsearch(input: &Value, target: &Value) -> Result<Value, Fault> {
    match input {
        Value::List(items) => {
            let mut lo: u64 = 0;
            let mut hi: u64 = items.len() as u64;
            let mut found: Option<u64> = None;
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                // jq compares the requested key to the pivot. On NaN this
                // relation is asymmetric and differs from the stable sort order.
                let c = value_cmp_at(target, &items[mid as usize], 0, OrderRule::Relation);
                if matches!(c, Ordering::Greater) {
                    lo = mid + 1;
                } else if matches!(c, Ordering::Less) {
                    hi = mid;
                } else {
                    found = Some(mid);
                    break;
                }
            }
            let at: i64 = match found {
                Some(i) => i as i64,
                None => 0 - 1 - lo as i64,
            };
            Ok(num_value(at))
        }
        other => {
            empty_indexable(other)?;
            Ok(num_value(-1))
        }
    }
}

// ---------------------------------------------------------------- indices / index / rindex
/// The number of Unicode scalars before byte `at`: jq 1.8 reports both regex match and string
/// `indices`/`index`/`rindex` offsets in Unicode codepoints.
pub(crate) fn cp_offset(s: &str, at: u64) -> u64 {
    let mut i: u64 = 0;
    let mut n: u64 = 0;
    while i < at {
        i = i + rt::text::scalar_len(s.as_bytes()[i as usize]);
        n = n + 1;
    }
    n
}

pub(crate) fn string_indices(hay: &str, needle: &str, out: &mut Vec<u64>) {
    if needle.is_empty() || hay.len() < needle.len() {
        return;
    }
    let mut start: u64 = 0;
    let mut counted_to: u64 = 0;
    let mut chars: u64 = 0;
    while (start + needle.len() as u64) <= hay.len() as u64 {
        let next: Option<u64> = match 'try_18: {
            Ok(Some(match rt::text::find_from(hay, needle, start) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(NotFound {}) => None,
        };
        let hit: u64 = match next {
            Some(value) => value,
            None => return,
        };
        chars += rt::text::char_count(&hay[counted_to as usize..hit as usize]);
        out.push_grown(chars);
        let step = rt::text::scalar_len(hay.as_bytes()[hit as usize]);
        start = hit + step;
        counted_to = start;
        chars += 1;
    }
}

/// True iff every element is a flat scalar with strictly transitive, reflexive `value_eq`
/// (excludes computed `+` numbers whose `f64` rounding is non-transitive against exact decimals,
/// `NaN`, and nested containers).
pub(crate) fn array_kmp_safe(vs: &Vec<Value>) -> bool {
    for i in 0u64..vs.len() as u64 {
        match &vs[i as usize] {
            Value::Null | Value::Bool(..) | Value::Str(..) => {}
            Value::Number(value) => {
                if is_computed_num(&value.text) || is_nan_text(&value.text) {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

pub(crate) fn array_indices(items: &Vec<Value>, pattern: &Value) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    match pattern {
        Value::List(sub) => {
            let m: u64 = sub.len() as u64;
            let n: u64 = items.len() as u64;
            if m == 0 || m > n {
                return out;
            }
            if m > 4 && array_kmp_safe(sub) && array_kmp_safe(items) {
                let mut pi: Vec<u64> = vec![0; m as usize];
                let mut k: u64 = 0;
                for i in 1u64..m {
                    while k > 0 && !value_eq(&sub[i as usize], &sub[k as usize]) {
                        k = pi[(k - 1) as usize];
                    }
                    if value_eq(&sub[i as usize], &sub[k as usize]) {
                        k += 1;
                    }
                    pi[i as usize] = k;
                }
                let mut j: u64 = 0;
                for i in 0u64..n {
                    while j > 0 && !value_eq(&items[i as usize], &sub[j as usize]) {
                        j = pi[(j - 1) as usize];
                    }
                    if value_eq(&items[i as usize], &sub[j as usize]) {
                        j += 1;
                    }
                    if j == m {
                        out.push_grown(i + 1 - m);
                        j = pi[(j - 1) as usize];
                    }
                }
                return out;
            }
            let mut i: u64 = 0;
            while i + m <= n {
                let same: bool = 'find_25: {
                    for k in 0..m {
                        if !value_eq(&items[(i + k) as usize], &sub[k as usize]) {
                            break 'find_25 false;
                        }
                    }
                    true
                };
                if same {
                    out.push_grown(i);
                }
                i = i + 1;
            }
        }
        _ => {
            for i in 0..items.len() as u64 {
                if value_eq(&items[i as usize], pattern) {
                    out.push_grown(i);
                }
            }
        }
    }
    out
}

pub(crate) fn subscript(input: &Value, key: &Value) -> Result<Value, Fault> {
    let steps: Vec<PathStep> = vec![dynamic_step(key)];
    path_value(input, &steps, 0)
}

pub(crate) fn hit_array(hits: &Vec<u64>) -> Value {
    let mut items = Vec::new();
    buf_reserve(&mut items, hits.len() as u64);
    for &i in hits.iter() {
        items.push_grown(num_value(i as i64));
    }
    list_of(items)
}

/// jq 1.8's `indices` wraps a scalar needle in a one-element pattern
/// for arrays, uses Unicode codepoint offsets for two strings, and otherwise
/// uses the same subscript operation as `.[key]`.
pub(crate) fn search_value(op: Builtin, input: &Value, needle: &Value) -> Result<Value, Fault> {
    let mut hits: Vec<u64> = Vec::new();
    if let Value::List(items) = input {
        hits = array_indices(items, needle);
    } else if let Value::Str(s) = input
        && let Value::Str(t) = needle
    {
        string_indices(s, t, &mut hits);
    } else {
        let value = subscript(input, needle)?;
        if matches!(op, Builtin::Indices) {
            return Ok(value);
        }
        if matches!(op, Builtin::Rindex) {
            let mut sliced = Vec::new();
            if let Err(err) =
                slice_into(&value, Some(SliceBound::Int(-1)), None, false, &mut sliced)
            {
                drop_value_iter(value);
                return Err(err.clone());
            }
            drop_value_iter(value);
            let tail = sliced.pop().expect("pop of an empty buffer");
            let res = match subscript(&tail, &num_value(0)) {
                Ok(v) => v,
                Err(err) => {
                    drop_value_iter(tail);
                    return Err(err);
                }
            };
            drop_value_iter(tail);
            return Ok(res);
        }
        let res = match subscript(&value, &num_value(0)) {
            Ok(v) => v,
            Err(err) => {
                drop_value_iter(value);
                return Err(err);
            }
        };
        drop_value_iter(value);
        return Ok(res);
    }
    if matches!(op, Builtin::Indices) {
        return Ok(hit_array(&hits));
    }
    if hits.is_empty() {
        return Ok(Value::Null);
    }
    let i = if matches!(op, Builtin::Index) {
        0u64
    } else {
        hits.len() as u64 - 1
    };
    Ok(num_value(hits[i as usize] as i64))
}

// ---------------------------------------------------------------- ltrimstr / rtrimstr / trimstr
/// `ltrimstr`, `rtrimstr` and `trimstr`: jq 1.8 defines all three via `startswith`/`endswith`,
/// raising `startswith() requires string inputs` or `endswith() requires string inputs` on
/// non-string inputs or arguments.
pub(crate) fn trimstr_apply(op: Builtin, input: &Value, arg: &Value) -> Result<Value, Fault> {
    if let Value::Str(s) = input
        && let Value::Str(affix) = arg
    {
        let start = if !matches!(op, Builtin::Rtrimstr) && s.starts_with(&**affix) {
            affix.len() as u64
        } else {
            0
        };
        let rest = &s[start as usize..s.len()];
        let end = if !matches!(op, Builtin::Ltrimstr) && rest.ends_with(&**affix) {
            rest.len() as u64 - affix.len() as u64
        } else {
            rest.len() as u64
        };
        if start == 0 && end == s.len() as u64 {
            return Ok(Value::Str(rt::owned(&s)));
        }
        return Ok(Value::Str(Str::from(&rest[..end as usize])));
    }
    if matches!(op, Builtin::Rtrimstr) {
        return Err(runtime("endswith() requires string inputs"));
    }
    Err(runtime("startswith() requires string inputs"))
}

// ---------------------------------------------------------------- dates
/// Days since 1970-01-01 for a proleptic Gregorian date, delegating to `std.time`.
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    // Callers keep m in 1..=12. Fold into one 400-year Gregorian era (146097 days)
    // so any year fits i32; add (d - 1) after so day rollover stays exact.
    let era: i64 = rt::i64_::div_floor(y, 400);
    let base: i64 = rt::time::days_from_civil(Date {
        year: rt::i64_::rem_floor(y, 400) as i32,
        month: m as u8,
        day: 1,
    });
    era * 146097 + (base + (d - 1))
}

pub(crate) fn civil_from_days(z0: i64, y: &mut i64, m: &mut i64, d: &mut i64) {
    // Fold via rem_floor (avoiding era * 146097 overflow near i64.MIN) so the offset
    // stays in 0..=146096, inside std.time.CIVIL_MIN_DAY..=CIVIL_MAX_DAY.
    let era: i64 = rt::i64_::div_floor(z0, 146097);
    let date: Date = rt::time::civil_from_days(rt::i64_::rem_floor(z0, 146097));
    *y = date.year as i64 + era * 400;
    *m = date.month as i64;
    *d = date.day as i64;
}

pub(crate) fn push_pad2(b: &mut Bytes, v: i64) {
    if v < 10 {
        rt::push_byte(b, 48);
    }
    rt::bytes::bytes_::push_i64(b, v);
}

pub(crate) fn push_pad4(b: &mut Bytes, v: i64) {
    if v < 1000 {
        rt::push_byte(b, 48);
    }
    if v < 100 {
        rt::push_byte(b, 48);
    }
    if v < 10 {
        rt::push_byte(b, 48);
    }
    rt::bytes::bytes_::push_i64(b, v);
}

/// `"2023-01-02T03:04:05Z"` -> seconds since the Unix epoch. The shape is strict, as jq's
/// `strptime("%Y-%m-%dT%H:%M:%SZ")` is.
pub(crate) fn parse_dateiso(s: &str) -> Option<i64> {
    if s.len() != 20 {
        return None;
    }
    if s.as_bytes()[4] != b'-' || s.as_bytes()[7] != b'-' || s.as_bytes()[10] != 84 {
        return None;
    }
    if s.as_bytes()[13] != b':' || s.as_bytes()[16] != b':' || s.as_bytes()[19] != b'Z' {
        return None;
    }
    let mut parts: [i64; 6] = [0i64; 6];
    let mut at: u64 = 0;
    for field in 0..6u64 {
        let width: u64 = if field == 0 { 4 } else { 2 };
        let mut v: i64 = 0;
        for k in 0..width {
            let c: u8 = s.as_bytes()[(at + k) as usize];
            if c < b'0' || c > b'9' {
                return None;
            }
            v = v * 10 + (c - 48) as i64;
        }
        parts[field as usize] = v;
        at = at + width;
        if field < 5 {
            at = at + 1;
        }
    }
    if parts[1] < 1 || parts[1] > 12 {
        return None;
    }
    if parts[2] < 1 || parts[2] > 31 {
        return None;
    }
    if parts[3] > 23 || parts[4] > 59 || parts[5] > 60 {
        return None;
    }
    let days: i64 = days_from_civil(parts[0], parts[1], parts[2]);
    Some(days * 86400 + parts[3] * 3600 + parts[4] * 60 + parts[5])
}

pub(crate) fn fromdate_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::Str(value) => match parse_dateiso(value) {
            Some(secs) => {
                out.push_grown(Value::Number(Number {
                    text: i64_text(secs),
                }));
                Ok(())
            }
            None => Err(runtime(&rt::text(&[
                &"date \"",
                &value,
                &"\" does not match \"%Y-%m-%dT%H:%M:%SZ\"",
            ]))),
        },
        other => Err(runtime(&rt::text(&[
            &value_noun(other),
            &" is not a date string",
        ]))),
    }
}

pub(crate) fn todate_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::Number(value) => {
            let secs_f: f64 = text_f64(&value.text);
            if secs_f.is_nan() || secs_f < -62135596800.0 || secs_f > 253402300799.0 {
                return Err(runtime("the date's seconds are out of range"));
            }
            let secs: i64 = secs_f as i64;
            let days: i64 = rt::i64_::div_floor(secs, 86400);
            let rem: i64 = rt::i64_::rem_floor(secs, 86400);
            let mut y: i64 = 0;
            let mut mo: i64 = 0;
            let mut d: i64 = 0;
            civil_from_days(days, &mut y, &mut mo, &mut d);
            let mut b: Bytes = Bytes::with_capacity(24);
            push_pad4(&mut b, y);
            rt::push_byte(&mut b, 45);
            push_pad2(&mut b, mo);
            rt::push_byte(&mut b, 45);
            push_pad2(&mut b, d);
            rt::push_byte(&mut b, 84);
            push_pad2(&mut b, rem / 3600);
            rt::push_byte(&mut b, 58);
            push_pad2(&mut b, rem % 3600 / 60);
            rt::push_byte(&mut b, 58);
            push_pad2(&mut b, rem % 60);
            rt::push_byte(&mut b, 90);
            out.push_grown(Value::Str(bytes_to_str(&b).unwrap_or_default()));
            Ok(())
        }
        other => Err(runtime(&rt::text(&[
            &value_noun(other),
            &" is not a number of seconds",
        ]))),
    }
}
