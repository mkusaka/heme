//! `apps/bjq/builtins/shapes.blood`.
use crate::*;

// ---------------------------------------------------------------- shapes
pub(crate) fn length_value(input: &Value) -> Result<Value, Fault> {
    match input {
        Value::Null => Ok(Value::Number(Number {
            text: Str::lit("0"),
        })),
        Value::Bool(..) => Err(runtime(&rt::text(&[&describe(input), &" has no length"]))),
        Value::Number(value) => Ok(positive_number(&value.text)),
        Value::Str(value) => Ok(Value::Number(Number {
            text: u64_text(rt::text::char_count(value)),
        })),
        Value::List(items) => Ok(Value::Number(Number {
            text: u64_text(items.len() as u64),
        })),
        Value::Object(JsonObj { keys, .. }) => Ok(Value::Number(Number {
            text: u64_text(keys.len() as u64),
        })),
    }
}

pub(crate) fn length_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    out.push_grown(length_value(input)?);
    Ok(())
}

pub(crate) fn u64_text(n: u64) -> Str {
    let mut s: Str = Str::new();
    rt::text::push_u64(&mut s, n);
    s
}

pub(crate) fn i64_text(n: i64) -> Str {
    let mut s: Str = Str::new();
    rt::text::push_i64(&mut s, n);
    s
}

pub(crate) fn keys_into(input: &Value, sorted: bool, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::Object(JsonObj { keys, .. }) => {
            let mut res: Vec<Value> = Vec::new();
            buf_reserve(&mut res, keys.len() as u64);
            if sorted && keys.len() > 1 {
                let mut order: Vec<u64> = Vec::with_capacity(keys.len());
                for i in 0..keys.len() as u64 {
                    order.push_grown(i);
                }
                rt::sure(rt::vec_::sort_by(
                    &mut order,
                    |&a, &b| -> Result<_, std::convert::Infallible> {
                        Ok(rt::text::cmp(&keys[a as usize], &keys[b as usize]))
                    },
                ));
                for i in 0..order.len() as u64 {
                    res.push_grown(Value::Str(keys[order[i as usize] as usize].clone()));
                }
            } else {
                for i in 0..keys.len() as u64 {
                    res.push_grown(Value::Str(keys[i as usize].clone()));
                }
            }
            out.push_grown(Value::List(res));
            Ok(())
        }
        Value::List(items) => {
            let mut res: Vec<Value> = Vec::new();
            buf_reserve(&mut res, items.len() as u64);
            for i in 0..items.len() as u64 {
                res.push_grown(Value::Number(Number { text: u64_text(i) }));
            }
            out.push_grown(Value::List(res));
            Ok(())
        }
        other => Err(runtime(&rt::text(&[&describe(other), &" has no keys"]))),
    }
}

/// `reverse`, `bsearch` and `combinations` all start by looking at
/// `length`. An empty string/object, null or zero never gets indexed.
pub(crate) fn empty_indexable(input: &Value) -> Result<(), Fault> {
    let mut size = Vec::new();
    length_into(input, &mut size)?;
    let len_val = size.pop().expect("pop of an empty buffer");
    let non_zero = as_f64(&len_val) != 0.0;
    drop_value_iter(len_val);
    if non_zero {
        fail_index_i64(input, 0)?;
    };
    Ok(())
}

pub(crate) fn reverse_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::List(items) => {
            let mut res: Vec<Value> = Vec::new();
            buf_reserve(&mut res, items.len() as u64);
            let mut i: u64 = items.len() as u64;
            while i > 0 {
                i = i - 1;
                res.push_grown(clone_value(&items[i as usize]));
            }
            out.push_grown(Value::List(res));
            Ok(())
        }
        other => {
            let mut size = Vec::new();
            length_into(other, &mut size)?;
            let len_val = size.pop().expect("pop of an empty buffer");
            if as_f64(&len_val) != 0.0 {
                let first_key = value_sub(&len_val, &num_value(1))?;
                drop_value_iter(len_val);
                let err = bad_index_fault(other, &first_key);
                drop_value_iter(first_key);
                return Err(err);
            }
            drop_value_iter(len_val);
            out.push_grown(list_of(Vec::new()));
            Ok(())
        }
    }
}

pub(crate) fn reverse_of_owned_into(mut input: Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    if !matches!(input, Value::List(_)) {
        reverse_into(&input, out)?;
        return Ok(());
    }
    match &mut input {
        Value::List(items) => {
            let items = rt::deep::take(items);
            let mut res: Vec<Value> = items;
            reverse_buf(&mut res);
            out.push_grown(Value::List(res));
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The `i64` a canonical JSON integer's text names (`1`, `-20`), or `None` for any other number
/// text, so exact integer arithmetic never leaves the integer domain.
#[inline]
pub(crate) fn canon_i64_text(text: &str) -> Option<i64> {
    match parse_canon_i64_key(text.as_bytes(), 0, text.len() as u64) {
        Some(key) => Some((key ^ 0x8000_0000_0000_0000) as i64),
        None => None,
    }
}

/// The largest magnitude an `f64` names exactly. Past it the double road rounds (`9007199254740992
/// + 1` is `9007199254740992`, as jq 1.7 answers), so the exact integer road stops here and the
/// double road keeps that rounding.
pub(crate) const EXACT_INT_MAX: i64 = 9007199254740992;

/// A computed integer as the text a value keeps: `+` first, the sentinel `double_text` writes
/// on every computed number, so comparisons read it as a double and printing renders it as
/// digits -- a `1 + 2` written back as a plain `3` literal would compare differently.
pub(crate) fn computed_i64_text(n: i64) -> Str {
    let mut s: Str = Str::lit("+");
    rt::text::push_i64(&mut s, n);
    s
}

#[inline]
pub(crate) fn int_text_sum(a: &str, b: &str, sub: bool) -> Option<Value> {
    let x: i64 = exact_int_key(a)?;
    let y: i64 = exact_int_key(b)?;
    let n: i64 = if sub { x - y } else { x + y };
    if n > EXACT_INT_MAX || n < -EXACT_INT_MAX {
        return None;
    }
    Some(Value::Number(Number {
        text: computed_i64_text(n),
    }))
}

#[inline]
pub(crate) fn int_text_mul(a: &str, b: &str) -> Option<Value> {
    let x: i64 = exact_int_key(a)?;
    let y: i64 = exact_int_key(b)?;
    if x < -31_622_776 || x > 31_622_776 || y < -31_622_776 || y > 31_622_776 {
        return None;
    }
    if (x == 0 && y < 0) || (y == 0 && x < 0) {
        return None;
    }
    Some(Value::Number(Number {
        text: computed_i64_text(x * y),
    }))
}

/// Parses a canonical plain JSON integer (`<= 18` digits, no `-0`, no leading zeros, no `.`/`e`)
/// into a sign-flipped `u64` sort key so unsigned radix sort orders signed values identically.
#[inline]
pub(crate) fn parse_canon_i64_key(data: &[u8], start: u64, end: u64) -> Option<u64> {
    if start >= end {
        return None;
    }
    let neg: bool = data[start as usize] == b'-';
    let p: u64 = if neg { start + 1 } else { start };
    let dlen: u64 = end - p;
    if dlen == 0 || dlen > 18 {
        return None;
    }
    let d0: u8 = data[p as usize];
    if d0 == b'0' {
        if dlen > 1 || neg {
            return None;
        }
        return Some(0x8000_0000_0000_0000);
    }
    if d0 < b'1' || d0 > b'9' {
        return None;
    }
    let mut acc: u64 = (d0 - b'0') as u64;
    let mut i: u64 = p + 1;
    while i < end {
        let c: u8 = data[i as usize];
        if !is_digit(c) {
            return None;
        }
        acc = acc * 10 + (c - b'0') as u64;
        i += 1;
    }
    let iv: i64 = if neg { 0 - acc as i64 } else { acc as i64 };
    Some(iv as u64 ^ 0x8000_0000_0000_0000)
}

/// Packs an exact integer in `[-EXACT_INT_MAX, EXACT_INT_MAX]` and its literal-vs-computed tag
/// into a `u64` (low bit = computed) so `by_key_core` can order by `u64` and still reconstruct the
/// exact `Value` if a later element forces the general path.
#[inline]
pub(crate) fn pack_exact_int_tag(text: &str) -> Option<u64> {
    let iv = exact_int_key(text)?;
    let shifted = (iv + EXACT_INT_MAX) as u64;
    Some((shifted << 1) | (if is_computed_num(text) { 1 } else { 0 }))
}

pub(crate) fn unpack_exact_int_tag(packed: u64) -> Value {
    let iv = (packed >> 1) as i64 - EXACT_INT_MAX;
    let text = if (packed & 1) != 0 {
        computed_i64_text(iv)
    } else {
        i64_text(iv)
    };
    Value::Number(Number { text })
}

/// Stable counting-sort permutation of `0..n` for keys mapped into `0..buckets`.
pub(crate) fn counting_order(
    n: u64,
    buckets: u64,
    mut bucket_of: impl FnMut(u64) -> u64,
) -> Vec<u64> {
    let mut starts: Vec<u64> = vec![0u64; (buckets + 1) as usize];
    for i in 0..n {
        let slot = bucket_of(i) + 1;
        starts[slot as usize] = starts[slot as usize] + 1;
    }
    for b in 0..buckets {
        starts[(b + 1) as usize] = starts[(b + 1) as usize] + starts[b as usize];
    }
    let mut order: Vec<u64> = vec![0u64; n as usize];
    for i in 0..n {
        let b = bucket_of(i);
        let at = starts[b as usize];
        order[at as usize] = i;
        starts[b as usize] = at + 1;
    }
    order
}

/// Stable ascending permutation of `0..keys.len` for non-empty `keys` in `[min_k, max_k]`:
/// counting sort for dense small spans, packed `(offset << 32) | index` radix sort when both span
/// and length fit in 32 bits, and stable `Vec.sort_by_key` otherwise.
pub(crate) fn int_key_order(keys: &[u64], min_k: u64, max_k: u64) -> Vec<u64> {
    let n = keys.len() as u64;
    let span = max_k - min_k;
    if span <= 65_536 && span <= n * 4 {
        return counting_order(n, span + 1, |i| keys[i as usize] - min_k);
    }
    if span <= u32::MAX as u64 && n <= u32::MAX as u64 {
        let mut packed: Vec<u64> = Vec::with_capacity(n as usize);
        for i in 0..n {
            packed.push_grown(((keys[i as usize] - min_k) << 32) | i);
        }
        rt::vec_::sort_u64(&mut packed);
        let mut raw: Vec<u64> = packed;
        for i in 0..n {
            raw[i as usize] = raw[i as usize] & u32::MAX as u64;
        }
        return raw;
    }
    let mut sorted = natural_order(n);
    rt::sure(rt::vec_::sort_by_key(
        &mut sorted,
        |&i| -> Result<_, std::convert::Infallible> { Ok(keys[i as usize]) },
    ));
    sorted
}

pub(crate) fn try_sort_canon_ints(items: &mut Vec<Value>, unique: bool) -> Option<Value> {
    let n = items.len() as u64;
    if n < KEY_COUNT_SORT_MIN {
        return None;
    }
    let mut keys: Vec<u64> = Vec::with_capacity(n as usize);
    let mut saw_lit = false;
    let mut saw_comp = false;
    let mut all_exact = true;
    let mut min_k: u64 = u64::MAX;
    let mut max_k: u64 = 0;
    for i in 0..n {
        let Value::Number(nv) = &items[i as usize] else {
            return None;
        };
        let t = &nv.text;
        let comp = is_computed_num(t);
        let start: u64 = if comp { 1 } else { 0 };
        let Some(k) = parse_canon_i64_key(t.as_bytes(), start, t.len() as u64) else {
            return None;
        };
        let iv = (k ^ 0x8000_0000_0000_0000) as i64;
        if iv < -EXACT_INT_MAX || iv > EXACT_INT_MAX {
            if comp {
                return None;
            }
            all_exact = false;
        }
        if comp {
            saw_comp = true;
        } else {
            saw_lit = true;
        }
        if k < min_k {
            min_k = k;
        }
        if k > max_k {
            max_k = k;
        }
        keys.push_grown(k);
    }
    // Past 2^53, a computed double can compare equal to a distinct literal integer (e.g. 2^53 == 2^53+1).
    if saw_lit && saw_comp && !all_exact {
        return None;
    }
    let order = int_key_order(&keys, min_k, max_k);
    let taken = std::mem::replace(items, Vec::new());
    let mode = if unique { ByMode::Unique } else { ByMode::Sort };
    let mut out = Vec::new();
    by_order_into(
        taken,
        &order,
        mode,
        |a, b| keys[a as usize] == keys[b as usize],
        &mut out,
    );
    Some(out.pop().expect("pop of an empty buffer"))
}

pub(crate) fn sort_and_dedup(items: Vec<Value>, unique: bool) -> Value {
    let mut cur = items;
    if let Some(fast) = try_sort_canon_ints(&mut cur, unique) {
        return fast;
    }
    let mut v: Vec<Value> = cur;
    rt::sure(rt::vec_::sort_by(
        &mut v,
        |a: &Value, b: &Value| -> Result<_, std::convert::Infallible> { Ok(value_cmp(a, b)) },
    ));
    if unique {
        rt::sure(rt::vec_::dedup_by(
            &mut v,
            |a: &Value, b: &Value| -> Result<_, std::convert::Infallible> { Ok(value_eq(a, b)) },
        ));
    }
    let sorted: Vec<Value> = v;
    Value::List(sorted)
}

/// In jq `sort_by(f)` first evaluates `map([f])`, even on objects.
/// Preserve the key filter's effects and its error before checking the
/// input/key pair. `min_by` and `max_by` use the same pair.
pub(crate) fn invalid_by(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    extreme: bool,
) -> Result<(), Fault> {
    let Value::Object(JsonObj { values, .. }) = input else {
        fail_iterate(input)?;
        return Ok(());
    };
    let mut keys = Vec::new();
    for i in 0..values.len() as u64 {
        keys.push_grown(eval_key_list(ast, arg, &values[i as usize])?);
    }
    Err(bad_order_pair(input, &list_of(keys), extreme))
}

pub(crate) fn bad_order_pair(rows: &Value, keys: &Value, extreme: bool) -> Fault {
    let pair = rt::text(&[&describe(rows), &" and ", &describe(keys)]);
    if extreme {
        runtime(&rt::text(&[&pair, &" cannot be iterated over"]))
    } else {
        runtime(&rt::text(&[
            &pair,
            &" cannot be sorted, as they are not both arrays",
        ]))
    }
}

pub(crate) fn invalid_sort(input: &Value, unique: bool) -> Result<(), Fault> {
    if !unique {
        return Err(runtime(&rt::text(&[
            &describe(input),
            &" cannot be sorted, as it is not an array",
        ])));
    }
    let Value::Object(JsonObj { values, .. }) = input else {
        fail_iterate(input)?;
        return Ok(());
    };
    let mut keys = Vec::new();
    for i in 0..values.len() as u64 {
        keys.push_grown(list_of(vec![clone_value(&values[i as usize])]));
    }
    Err(bad_order_pair(input, &list_of(keys), false))
}

pub(crate) fn sorted_into(input: &Value, unique: bool, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::List(items) => {
            let mut cp = Vec::new();
            buf_reserve(&mut cp, items.len() as u64);
            for i in 0..items.len() as u64 {
                cp.push_grown(clone_value(&items[i as usize]));
            }
            out.push_grown(sort_and_dedup(cp, unique));
            Ok(())
        }
        other => invalid_sort(other, unique),
    }
}

pub(crate) fn sorted_of_owned_into(
    mut input: Value,
    unique: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if !matches!(input, Value::List(_)) {
        invalid_sort(&input, unique)?;
        return Ok(());
    }
    match &mut input {
        Value::List(items) => {
            let items = rt::deep::take(items);
            {
                out.push_grown(sort_and_dedup(items, unique));
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

pub(crate) fn minmax_into(input: &Value, which: End, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::List(items) => {
            if items.is_empty() {
                out.push_grown(Value::Null);
                return Ok(());
            }
            let mut best: u64 = 0;
            for i in 1..items.len() as u64 {
                if prefer_row(
                    &items[i as usize],
                    &items[best as usize],
                    which,
                    OrderRule::Relation,
                ) {
                    best = i;
                }
            }
            out.push_grown(clone_value(&items[best as usize]));
            Ok(())
        }
        other => Err(bad_order_pair(other, other, true)),
    }
}

pub(crate) fn eval_key_list(ast: &mut Ast, arg: NodeId, elem: &Value) -> Result<Value, Fault> {
    let mut kitems: Vec<Value> = Vec::new();
    eval_into(ast, arg, elem, &mut kitems)?;
    Ok(Value::List(kitems))
}

/// `sort_by(f)`, `unique_by(f)`, and `group_by(f)`: evaluates `[f]` per array element and sorts
/// stably by `[f]` (matching jq 1.7 multi-key and empty-key semantics).
///
/// Two things keep this off the cloning road. A key of exactly one output **is** that output:
/// `[x]` compares, groups and dedupes exactly like `x`, so the one-element list per element is
/// not built at all (it comes back only when some element makes zero or several outputs, where
/// `[]` and `[x, y]` really are distinguished). And when that single output is the text of a
/// member (`.kind`), the ordering is a counting sort over the distinct texts: five kinds across
/// 285k elements cost 285k lookups, not 5M list comparisons.
pub(crate) fn by_key_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    mode: ByMode,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match input {
        Value::List(items) => {
            let mut cp = Vec::new();
            buf_reserve(&mut cp, items.len() as u64);
            for i in 0..items.len() as u64 {
                cp.push_grown(clone_value(&items[i as usize]));
            }
            by_key_core(ast, arg, cp, mode, out)
        }
        other => invalid_by(ast, arg, other, false),
    }
}

/// `sort_by(f)`/`unique_by(f)`/`group_by(f)` on an array this evaluator owns: every element moves
/// out of `items` into the result instead of being cloned, so grouping a 17 MB array costs the
/// array, not a second copy of it.
pub(crate) fn by_key_owned_into(
    ast: &mut Ast,
    arg: NodeId,
    mut input: Value,
    mode: ByMode,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if !matches!(input, Value::List(_)) {
        invalid_by(ast, arg, &input, false)?;
        return Ok(());
    }
    match &mut input {
        Value::List(items) => {
            let items = rt::deep::take(items);
            by_key_core(ast, arg, items, mode, out)
        }
        _ => Ok(()),
    }
}

/// Below this many elements the setup for the counting sort outweighs a comparison sort.
pub(crate) const KEY_COUNT_SORT_MIN: u64 = 32;

/// Below this many distinct member texts the intern table scans `texts` instead of hashing, so a
/// handful of kinds costs no table at all.
pub(crate) const KEY_TABLE_SCAN: u64 = 16;

/// The distinct texts of the keys seen so far, each held once: `rank` answers the position of
/// `text` in that list, cloning it only the first time it appears.
#[derive(Debug)]
pub struct KeyTable {
    pub texts: Vec<Str>,
    pub index: Map<Str, u64>,
    pub indexed: bool,
}

impl KeyTable {
    pub fn new() -> KeyTable {
        KeyTable {
            texts: Vec::new(),
            index: rt::Map::<Str, u64>::new(),
            indexed: false,
        }
    }
}

impl KeyTable {
    /// Builds the hash table once the scan grows too wide, exactly as `ObjAccum` does.
    pub fn promote(&mut self) {
        if self.indexed {
            return;
        }
        let mut m: Map<Str, u64> = rt::Map::<Str, u64>::with_capacity(self.texts.len() as u64 * 4);
        for i in 0..self.texts.len() as u64 {
            m.insert_str_view(&self.texts[i as usize], i);
        }
        self.index = m;
        self.indexed = true;
    }
}

impl KeyTable {
    pub fn rank(&mut self, text: &str) -> u64 {
        if self.indexed {
            match self.index.lookup_str(text) {
                Some(i) => return i,
                None => {}
            }
        } else {
            for i in 0..self.texts.len() as u64 {
                if self.texts[i as usize] == *text {
                    return i;
                }
            }
        }
        let i: u64 = self.texts.len() as u64;
        self.texts.push_grown(rt::owned(&text));
        if self.indexed {
            self.index.insert_str_view(&self.texts[i as usize], i);
        } else if self.texts.len() as u64 >= KEY_TABLE_SCAN {
            self.promote();
        }
        i
    }
}

/// The member name when `arg` is one plain field access (`.kind`): the shape `group_by` and
/// `sort_by` are almost always asked for, and the only one that reads its key without cloning it.
pub(crate) fn single_field_name(ast: &Ast, arg: NodeId) -> Option<Str> {
    match &ast.nodes[arg.raw as usize] {
        Node::Field {
            name,
            optional: false,
        } => Some(rt::owned(&name)),
        _ => None,
    }
}

/// The rank of `.name`'s text for every element, `false` as soon as one element has no such
/// member or it is not a string (a key that sorts outside the strings, which the general path
/// orders by jq's total order). Nothing is consumed, so a partial table is simply dropped.
pub(crate) fn field_text_ranks(
    items: &Vec<Value>,
    name: &str,
    table: &mut KeyTable,
    ranks: &mut Vec<u64>,
) -> bool {
    for i in 0..items.len() as u64 {
        match &items[i as usize] {
            Value::Object(obj) => match json_obj_find_idx(obj, name) {
                Some(pos) => match &obj.values[pos as usize] {
                    Value::Str(text) => ranks.push_grown(table.rank(text)),
                    _ => return false,
                },
                None => return false,
            },
            _ => return false,
        }
    }
    true
}

/// The ascending element order a set of interned ranks asks for: sort the distinct texts, then
/// place each element by its text's position, keeping elements with the same text in input order.
pub(crate) fn rank_order(table: &KeyTable, ranks: &Vec<u64>) -> Vec<u64> {
    let d: u64 = table.texts.len() as u64;
    let mut by_text: Vec<u64> = natural_order(d);
    rt::sure(rt::vec_::sort_by(
        &mut by_text,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            Ok(rt::text::cmp(
                &table.texts[a as usize],
                &table.texts[b as usize],
            ))
        },
    ));
    let mut rank_of_sorted: Vec<u64> = vec![0; d as usize];
    for k in 0..d {
        rank_of_sorted[by_text[k as usize] as usize] = k;
    }
    counting_order(ranks.len() as u64, d, |i| {
        rank_of_sorted[ranks[i as usize] as usize]
    })
}

pub(crate) fn by_key_core(
    ast: &mut Ast,
    arg: NodeId,
    items: Vec<Value>,
    mode: ByMode,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let n: u64 = items.len() as u64;
    if n == 0 {
        out.push_grown(Value::List(Vec::new()));
        return Ok(());
    }
    if n >= KEY_COUNT_SORT_MIN {
        match single_field_name(ast, arg) {
            Some(name) => {
                let mut table: KeyTable = KeyTable::new();
                let mut ranks: Vec<u64> = Vec::new();
                buf_reserve(&mut ranks, n);
                if field_text_ranks(&items, &name, &mut table, &mut ranks) {
                    let order: Vec<u64> = rank_order(&table, &ranks);
                    by_order_into(
                        items,
                        &order,
                        mode,
                        |a, b| ranks[a as usize] == ranks[b as usize],
                        out,
                    );
                    if matches!(mode, ByMode::Group) {
                        let grouped = out.pop().expect("pop of an empty buffer");
                        out.push_grown(guard_container_depth(ast, grouped, 1)?);
                    }
                    return Ok(());
                }
            }
            None => {}
        }
    }
    let mut keys: Vec<Value> = Vec::new();
    let mut counts: Vec<u64> = Vec::new();
    let mut branched: bool = false;
    let mut start_i: u64 = 0;
    let mut made: Vec<Value> = Vec::new();
    if n >= KEY_COUNT_SORT_MIN && !multiple(&ast.flow, arg) {
        let mut ikeys: Vec<u64> = Vec::new();
        buf_reserve(&mut ikeys, n);
        let mut min_k: u64 = u64::MAX;
        let mut max_k: u64 = 0;
        let mut all_int = true;
        let mut i: u64 = 0;
        while i < n {
            eval_into(ast, arg, &items[i as usize], &mut made)?;
            let got: Option<Value> = if made.is_empty() {
                None
            } else {
                Some(made.pop().expect("pop of an empty buffer"))
            };
            let packed_opt: Option<u64> = match &got {
                Some(Value::Number(nv)) => pack_exact_int_tag(&nv.text),
                _ => None,
            };
            if let Some(pk) = packed_opt {
                let k = pk >> 1;
                if k < min_k {
                    min_k = k;
                }
                if k > max_k {
                    max_k = k;
                }
                ikeys.push_grown(pk);
                i += 1;
                continue;
            }
            buf_reserve(&mut keys, n);
            buf_reserve(&mut counts, n);
            for p in 0..i {
                keys.push_grown(unpack_exact_int_tag(ikeys[p as usize]));
                counts.push_grown(1);
            }
            match got {
                Some(kv) => {
                    keys.push_grown(kv);
                    counts.push_grown(1);
                }
                None => {
                    keys.push_grown(Value::List(Vec::new()));
                    counts.push_grown(0);
                    branched = true;
                }
            }
            start_i = i + 1;
            all_int = false;
            break;
        }
        if all_int {
            for j in 0..n {
                ikeys[j as usize] = ikeys[j as usize] >> 1;
            }
            let order = int_key_order(&ikeys[..n as usize], min_k, max_k);
            by_order_into(
                items,
                &order,
                mode,
                |a, b| ikeys[a as usize] == ikeys[b as usize],
                out,
            );
            if matches!(mode, ByMode::Group) {
                let grouped = out.pop().expect("pop of an empty buffer");
                out.push_grown(guard_container_depth(ast, grouped, 1)?);
            }
            return Ok(());
        }
    } else {
        buf_reserve(&mut keys, n);
        buf_reserve(&mut counts, n);
    }
    for i in start_i..n {
        eval_into(ast, arg, &items[i as usize], &mut made)?;
        let k: u64 = made.len() as u64;
        counts.push_grown(k);
        if k == 1 {
            keys.push_grown(made.pop().expect("pop of an empty buffer"));
        } else if k == 0 {
            branched = true;
            keys.push_grown(Value::List(Vec::new()));
        } else {
            branched = true;
            let list_items: Vec<Value> = std::mem::replace(&mut made, Vec::new());
            keys.push_grown(Value::List(list_items));
        }
    }
    if branched {
        // Zero or several outputs anywhere means the keys are lists, so the single-output keys
        // must compare as one-element lists too.
        for i in 0..n {
            if counts[i as usize] == 1 {
                let single: Value = take_slot_null(&mut keys, i);
                keys[i as usize] = Value::List(vec![single]);
            }
        }
    }
    let mut sorted: Vec<u64> = natural_order(n);
    rt::sure(rt::vec_::sort_by(
        &mut sorted,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            let c: Ordering = value_cmp(&keys[a as usize], &keys[b as usize]);
            if matches!(c, Ordering::Equal) {
                Ok(a.cmp(&b))
            } else {
                Ok(c)
            }
        },
    ));
    let order: Vec<u64> = sorted;
    by_order_into(
        items,
        &order,
        mode,
        |a, b| value_eq(&keys[a as usize], &keys[b as usize]),
        out,
    );
    if matches!(mode, ByMode::Group) {
        let grouped = out.pop().expect("pop of an empty buffer");
        out.push_grown(guard_container_depth(ast, grouped, 1)?);
    };
    Ok(())
}

/// Emits `items` reordered into the ascending `order` permutation, as `sort_by`, `unique_by` and
/// `group_by` ask. `Sort` cycles in place via bitwise swaps; `Unique` and `Group` move each slot
/// straight out via `std.mem.replace`, so neither the array nor its members are copied.
pub(crate) fn by_order_into(
    items: Vec<Value>,
    order: &Vec<u64>,
    mode: ByMode,
    mut same: impl FnMut(u64, u64) -> bool,
    out: &mut Vec<Value>,
) {
    let mut all: Vec<Value> = items;
    let n: u64 = all.len() as u64;
    if matches!(mode, ByMode::Sort) {
        let mut dst: Vec<u64> = vec![0; n as usize];
        for i in 0..n {
            dst[order[i as usize] as usize] = i;
        }
        let mut i: u64 = 0;
        while i < n {
            while dst[i as usize] != i {
                let j: u64 = dst[i as usize];
                all.swap(i as usize, j as usize);
                dst.swap(i as usize, j as usize);
            }
            i = i + 1;
        }
        out.push_grown(Value::List(all));
        return;
    }
    let mut res: Vec<Value> = Vec::new();
    let mut cur: Vec<Value> = Vec::new();
    if matches!(mode, ByMode::Unique) {
        buf_reserve(&mut res, n);
    }
    let mut prev: u64 = 0;
    for k in 0..n {
        let at: u64 = order[k as usize];
        let joins: bool = k > 0 && same(prev, at);
        if matches!(mode, ByMode::Unique) {
            if !joins {
                res.push_grown(std::mem::replace(&mut all[at as usize], Value::Null));
            }
        } else {
            if !joins {
                if k > 0 {
                    res.push_grown(Value::List(cur));
                }
                cur = Vec::new();
            }
            cur.push_grown(std::mem::replace(&mut all[at as usize], Value::Null));
        }
        prev = at;
    }
    if matches!(mode, ByMode::Group) {
        res.push_grown(Value::List(cur));
    } else {
        drain_buf_iter(&mut all);
    }
    out.push_grown(Value::List(res));
}

pub(crate) fn minmax_by_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    which: End,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match input {
        Value::List(items) => {
            if items.is_empty() {
                out.push_grown(Value::Null);
                return Ok(());
            }
            let mut best_i: u64 = 0;
            let mut best_k: Value = eval_key_list(ast, arg, &items[0])?;
            for i in 1..items.len() as u64 {
                let k: Value = eval_key_list(ast, arg, &items[i as usize])?;
                if prefer_row(&k, &best_k, which, OrderRule::Relation) {
                    best_i = i;
                    best_k = k;
                }
            }
            out.push_grown(clone_value(&items[best_i as usize]));
            Ok(())
        }
        other => invalid_by(ast, arg, other, true),
    }
}

#[inline]
pub(crate) fn bytes_into_str(b: Bytes) -> Str {
    if b.len() <= 23 {
        bytes_to_str(&b).unwrap_or_default()
    } else {
        rt::bytes_into_str(b).unwrap_or_default()
    }
}

pub(crate) fn join_str_prefix(
    items: &Vec<Value>,
    head: &str,
    from: u64,
    to: u64,
    total: u64,
) -> Str {
    let mut buf_out = Bytes::with_capacity(total as usize);
    rt::push_bytes(&mut buf_out, head.as_bytes());
    for i in from..to {
        if let Value::Str(bv) = &items[i as usize] {
            rt::push_bytes(&mut buf_out, bv.as_bytes());
        }
    }
    bytes_into_str(buf_out)
}

pub(crate) fn join_list_prefix(
    items: &Vec<Value>,
    head: &Vec<Value>,
    from: u64,
    to: u64,
    total: u64,
) -> Value {
    let mut res = Vec::new();
    buf_reserve(&mut res, total);
    for k in 0..head.len() as u64 {
        res.push_grown(clone_value(&head[k as usize]));
    }
    for i in from..to {
        if let Value::List(bi) = &items[i as usize] {
            for k in 0..bi.len() as u64 {
                res.push_grown(clone_value(&bi[k as usize]));
            }
        }
    }
    Value::List(res)
}

pub(crate) fn fail_add_owned(lhs: Value, rhs: &Value) -> Fault {
    let err = arithmetic_fault(&lhs, rhs, "added");
    drop_value_iter(lhs);
    err
}

pub(crate) fn add_items_into(items: &Vec<Value>, out: &mut Vec<Value>) -> Result<(), Fault> {
    let n: u64 = items.len() as u64;
    let mut first: u64 = n;
    for i in 0..n {
        if !matches!(items[i as usize], Value::Null) {
            first = i;
            break;
        }
    }
    if first == n {
        out.push_grown(Value::Null);
        return Ok(());
    }
    let mut second: u64 = n;
    for i in first + 1..n {
        if !matches!(items[i as usize], Value::Null) {
            second = i;
            break;
        }
    }
    if second == n {
        out.push_grown(clone_value(&items[first as usize]));
        return Ok(());
    }
    match &items[first as usize] {
        Value::Number(av) => {
            let mut sum: f64 = text_f64(&av.text);
            for i in second..n {
                match &items[i as usize] {
                    Value::Null => {}
                    Value::Number(bv) => {
                        sum = sum + text_f64(&bv.text);
                    }
                    _ => {
                        if i == second {
                            return Err(arithmetic_fault(
                                &items[first as usize],
                                &items[i as usize],
                                "added",
                            ));
                        }
                        return Err(arithmetic_fault(
                            &number_of(sum),
                            &items[i as usize],
                            "added",
                        ));
                    }
                }
            }
            out.push_grown(number_of(sum));
            Ok(())
        }
        Value::Str(av) => {
            let mut total: u64 = av.len() as u64;
            for i in second..n {
                match &items[i as usize] {
                    Value::Null => {}
                    Value::Str(bv) => {
                        total = total + bv.len() as u64;
                    }
                    _ => {
                        return Err(arithmetic_fault(
                            &Value::Str(join_str_prefix(items, av, second, i, total)),
                            &items[i as usize],
                            "added",
                        ));
                    }
                }
            }
            out.push_grown(Value::Str(join_str_prefix(items, av, second, n, total)));
            Ok(())
        }
        Value::List(ai) => {
            let mut total: u64 = ai.len() as u64;
            for i in second..n {
                match &items[i as usize] {
                    Value::Null => {}
                    Value::List(bi) => {
                        total = total + bi.len() as u64;
                    }
                    _ => {
                        return Err(fail_add_owned(
                            join_list_prefix(items, ai, second, i, total),
                            &items[i as usize],
                        ));
                    }
                }
            }
            out.push_grown(join_list_prefix(items, ai, second, n, total));
            Ok(())
        }
        Value::Object { .. } => {
            let mut acc: ObjAccum = ObjAccum::from_value(&items[first as usize]);
            for i in second..n {
                match &items[i as usize] {
                    Value::Null => {}
                    Value::Object(JsonObj { keys, values, .. }) => {
                        for k in 0..keys.len() as u64 {
                            acc.set(&keys[k as usize], clone_value(&values[k as usize]));
                        }
                    }
                    _ => return Err(fail_add_owned(acc.into_value(), &items[i as usize])),
                }
            }
            out.push_grown(acc.into_value());
            Ok(())
        }
        _ => Err(arithmetic_fault(
            &items[first as usize],
            &items[second as usize],
            "added",
        )),
    }
}

pub(crate) fn add_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::List(items) => add_items_into(items, out),
        Value::Object(JsonObj { values, .. }) => add_items_into(values, out),
        other => fail_iterate(other),
    }
}

pub(crate) fn tostring_into(input: &Value, out: &mut Vec<Value>) {
    match input {
        Value::Str(value) => out.push_grown(Value::Str(rt::owned(&value))),
        other => out.push_grown(Value::Str(to_json_text(other))),
    }
}

/// `fromjson` consumes the entire string. jq renders only the prefix
/// before a NUL in the diagnostic; `tonumber` also parses just that prefix.
pub(crate) fn parse_text(text: &str) -> Result<Value, Fault> {
    let data = text.as_bytes().to_vec();
    let doc = strip_utf8_bom(&data);
    Ok(match decode_document(doc, MAX_DOCUMENT_DEPTH) {
        Ok(v) => v,
        Err(Fault { msg, .. }) => {
            return Err(runtime(&rt::text(&[
                &msg,
                &" (while parsing '",
                &before_nul(text),
                &"')",
            ])));
        }
    })
}

pub(crate) fn fromjson_into(
    ast: &mut Ast,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let Value::Str(text) = input else {
        return Err(runtime(&rt::text(&[
            &describe(input),
            &" only strings can be parsed",
        ])));
    };
    let parsed = parse_text(text)?;
    observe_value_depth(ast, &parsed);
    out.push_grown(parsed);
    Ok(())
}

/// Whether `s` spells `word` in ASCII, ignoring case: jq's JSON parser reads `nan`, `inf` and
/// `infinity` however they are capitalized.
pub(crate) fn word_ignoring_case(s: &str, word: &str) -> bool {
    if s.len() != word.len() {
        return false;
    }
    for i in 0..s.len() as u64 {
        if s.as_bytes()[i as usize].to_ascii_lowercase()
            != word.as_bytes()[i as usize].to_ascii_lowercase()
        {
            return false;
        }
    }
    true
}

/// The C-string boundary used by jq for JSON atom parsing and error previews.
pub(crate) fn before_nul(s: &str) -> Str {
    match rt::text::find_byte_from(s, 0, |c| c == 0) {
        Some(at) => Str::from(&s[..at as usize]),
        None => Str::from(&s[..s.len()]),
    }
}

/// jq 1.8 converts a whole string, including bytes after NUL. Unlike `fromjson`,
/// `tonumber` permits neither surrounding whitespace nor a second token.
pub(crate) fn tonumber_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    let converted: Option<Value> = match input {
        Value::Number(_) => Some(input.clone()),
        Value::Str(value) => loose_number(value).ok(),
        _ => None,
    };
    let Some(number) = converted else {
        return Err(runtime(&rt::text(&[
            &describe(input),
            &" cannot be parsed as a number",
        ])));
    };
    out.push_grown(number);
    Ok(())
}

pub(crate) fn toboolean_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::Bool(value) => {
            out.push_grown(Value::Bool(*value));
            Ok(())
        }
        Value::Str(value) => {
            if value == "true" {
                out.push_grown(Value::Bool(true));
                Ok(())
            } else if value == "false" {
                out.push_grown(Value::Bool(false));
                Ok(())
            } else {
                Err(runtime(&rt::text(&[
                    &describe(input),
                    &" cannot be parsed as a boolean",
                ])))
            }
        }
        _ => Err(runtime(&rt::text(&[
            &describe(input),
            &" cannot be parsed as a boolean",
        ]))),
    }
}

pub(crate) fn add_fold_step(mut acc: Value, mut cur: Value) -> Result<Value, Fault> {
    if matches!(acc, Value::Null) {
        return Ok(cur);
    }
    if matches!(cur, Value::Null) {
        return Ok(acc);
    }
    if matches!(acc, Value::Str(_)) && matches!(cur, Value::Str(_)) {
        let mut left = match &mut acc {
            Value::Str(value) => {
                let value = rt::deep::take(value);
                value
            }
            _ => Str::new(),
        };
        let right = match &mut cur {
            Value::Str(value) => {
                let value = rt::deep::take(value);
                value
            }
            _ => Str::new(),
        };
        left.push_str(&right);
        return Ok(Value::Str(left));
    }
    if (matches!(acc, Value::List(_)) || matches!(acc, Value::Object(_)))
        && kind_rank(&acc) == kind_rank(&cur)
    {
        return value_add_owned(acc, cur);
    }
    let sum = match value_add(&acc, &cur) {
        Ok(v) => v,
        Err(err) => {
            drop_value_iter(acc);
            drop_value_iter(cur);
            return Err(err);
        }
    };
    drop_value_iter(acc);
    drop_value_iter(cur);
    Ok(sum)
}

/// `add(f)`: `reduce f as $x (null; . + $x)`, folding each streamed output into the owned
/// accumulator slot without materializing the stream.
pub(crate) fn add_by_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let slot = begin_fold(ast, Value::Null)?;
    let end_44__ = 'defer_44: {
        let conts: Vec<Cont> = vec![Cont {
            id: arg,
            env: ast.cur,
            kind: ContKind::Add(slot),
        }];
        let mut sink = sink_buf(Vec::new());
        let failed: Option<Fault> = {
            let _layer_46 = DiscardStdio::provide();

            match 'try_45: {
                match eval_stage_limited(ast, arg, &conts, 0, input, None, &mut sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_45 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(err) => Some(err),
            }
        };
        if let Some(err) = &failed {
            Fold::drain_iter(&mut ast.folds[slot as usize]);
            break 'defer_44 Err(err.clone());
        }
        out.push_grown(match end_fold(ast, slot) {
            Ok(v) => v,
            Err(e) => break 'defer_44 Err(e),
        });
        Ok(())
    };
    ast.folds.truncate(slot as usize);
    end_44__
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum AddKind {
    Empty,
    Num,
    Str,
    List,
    Obj,
    Other,
    Failed,
}

/// Streaming accumulator for fused `[body] | add`. Defers both the outer-array `MAX_TREE_DEPTH`
/// fault and the first `add` type error until `body` finishes, so inner `try` blocks, `break`,
/// and later `error(...)` calls match materializing `[body]` before calling `add`.
/// (`add(f)` stays on `ContKind.Add` because its type errors fail eagerly and bypass inner `try`.)
#[derive(Debug)]
pub(crate) struct AddFold {
    pub(crate) kind: AddKind,
    pub(crate) first_num: Option<Value>,
    pub(crate) isum: i64,
    pub(crate) fsum: f64,
    pub(crate) num_is_float: bool,
    pub(crate) text: Bytes,
    pub(crate) list: Vec<Value>,
    pub(crate) obj: ObjAccum,
    pub(crate) other: Value,
    pub(crate) scratch: Vec<Value>,
    pub(crate) depth_err: Option<Fault>,
    pub(crate) err: Option<Fault>,
    pub(crate) max_depth_ub: u64,
}

pub(crate) fn add_fold_drain(af: &mut AddFold) {
    drop_opt_value_iter(std::mem::replace(&mut af.first_num, None));
    drain_buf_iter(&mut af.list);
    let obj = std::mem::replace(&mut af.obj, ObjAccum::new());
    let mut ov = obj.values;
    drain_buf_iter(&mut ov);
    drop_value_iter(std::mem::replace(&mut af.other, Value::Null));
    drain_buf_iter(&mut af.scratch);
    af.text = Bytes::new();
    af.kind = AddKind::Empty;
}

pub(crate) fn add_fold_take_num(af: &mut AddFold) -> Value {
    if let Some(v) = std::mem::replace(&mut af.first_num, None) {
        return v;
    }
    if af.num_is_float {
        number_of(af.fsum)
    } else {
        Value::Number(Number {
            text: computed_i64_text(af.isum),
        })
    }
}

pub(crate) fn add_fold_fail(af: &mut AddFold, lhs: Value, rhs: &Value) {
    af.err = Some(fail_add_owned(lhs, rhs));
    add_fold_drain(af);
    af.kind = AddKind::Failed;
}

pub(crate) fn add_fold_check_depth(
    af: &mut AddFold,
    v: Value,
    inner_wrap: u64,
) -> Result<Option<Value>, Fault> {
    let cv = check_virtual_elem_depth(v, inner_wrap, &mut af.max_depth_ub, &mut af.depth_err)?;
    if matches!(af.depth_err, Some(_)) {
        drop_value_iter(cv);
        add_fold_drain(af);
        af.kind = AddKind::Failed;
        return Ok(None);
    }
    Ok(Some(cv))
}

pub(crate) fn add_fold_push_num(af: &mut AddFold, text: &str) {
    if matches!(af.first_num, Some(_)) {
        af.first_num = None;
    }
    if !af.num_is_float {
        if let Some(x) = exact_int_key(text) {
            let s = af.isum + x;
            if s >= -EXACT_INT_MAX && s <= EXACT_INT_MAX {
                af.isum = s;
                return;
            }
            af.num_is_float = true;
            af.fsum = af.isum as f64 + x as f64;
            return;
        }
        af.num_is_float = true;
        af.fsum = af.isum as f64;
    }
    af.fsum += text_f64(text);
}

pub(crate) fn add_fold_push(af: &mut AddFold, v: Value) -> Result<(), Fault> {
    let Some(mut cur) = add_fold_check_depth(af, v, 0)? else {
        return Ok(());
    };
    if matches!(af.kind, AddKind::Failed) || matches!(cur, Value::Null) {
        drop_value_iter(cur);
        return Ok(());
    }
    match af.kind {
        AddKind::Empty => match &mut cur {
            Value::Number(nv) => {
                let nv = rt::deep::take(nv);
                if let Some(x) = exact_int_key(&nv.text) {
                    af.isum = x;
                    af.num_is_float = false;
                } else {
                    af.fsum = text_f64(&nv.text);
                    af.num_is_float = true;
                }
                af.first_num = Some(Value::Number(nv));
                af.kind = AddKind::Num;
                Ok(())
            }
            Value::Str(s) => {
                let s = rt::deep::take(s);
                rt::push_bytes(&mut af.text, s.as_bytes());
                af.kind = AddKind::Str;
                Ok(())
            }
            Value::List(items) => {
                let items = rt::deep::take(items);
                af.list = items;
                af.kind = AddKind::List;
                Ok(())
            }
            Value::Object(obj) => {
                let obj = rt::deep::take(obj);
                af.obj = ObjAccum::from_json_obj(obj);
                af.kind = AddKind::Obj;
                Ok(())
            }
            other => {
                let other = rt::deep::take(other);
                af.other = other;
                af.kind = AddKind::Other;
                Ok(())
            }
        },
        AddKind::Num => match &cur {
            Value::Number(nv) => {
                add_fold_push_num(af, &nv.text);
                Ok(())
            }
            _ => {
                let lhs = add_fold_take_num(af);
                add_fold_fail(af, lhs, &cur);
                drop_value_iter(cur);
                Ok(())
            }
        },
        AddKind::Str => match &cur {
            Value::Str(s) => {
                rt::push_bytes(&mut af.text, s.as_bytes());
                Ok(())
            }
            _ => {
                let b = std::mem::replace(&mut af.text, Bytes::new());
                add_fold_fail(af, Value::Str(bytes_into_str(b)), &cur);
                drop_value_iter(cur);
                Ok(())
            }
        },
        AddKind::List => {
            if matches!(cur, Value::List(_)) {
                let Value::List(more) = &mut cur else {
                    return Ok(());
                };
                let more = rt::deep::take(more);
                move_buf_into(more, &mut af.list);
                Ok(())
            } else {
                let lhs = Value::List(std::mem::replace(&mut af.list, Vec::new()));
                add_fold_fail(af, lhs, &cur);
                drop_value_iter(cur);
                Ok(())
            }
        }
        AddKind::Obj => {
            if matches!(cur, Value::Object(_)) {
                let Value::Object(obj) = &mut cur else {
                    return Ok(());
                };
                let obj = rt::deep::take(obj);
                let ks = obj.keys;
                let mut vs = obj.values;
                for i in 0..ks.len() as u64 {
                    af.obj.set(
                        &ks[i as usize],
                        std::mem::replace(&mut vs[i as usize], Value::Null),
                    );
                }
                Ok(())
            } else {
                let lhs = std::mem::replace(&mut af.obj, ObjAccum::new()).into_value();
                add_fold_fail(af, lhs, &cur);
                drop_value_iter(cur);
                Ok(())
            }
        }
        AddKind::Other => {
            let lhs = std::mem::replace(&mut af.other, Value::Null);
            add_fold_fail(af, lhs, &cur);
            drop_value_iter(cur);
            Ok(())
        }
        AddKind::Failed => {
            drop_value_iter(cur);
            Ok(())
        }
    }
}

pub(crate) fn add_fold_push_borrowed(af: &mut AddFold, v: &Value) -> Result<(), Fault> {
    if matches!(v, Value::Null) {
        return Ok(());
    }
    if matches!(af.kind, AddKind::Failed) {
        if matches!(v, Value::List(_) | Value::Object(_)) && has_depth_at_least(v, FAST_WALK_DEPTH)
        {
            add_fold_push(af, clone_value(v))?;
        }
        return Ok(());
    }
    if matches!(af.kind, AddKind::Empty | AddKind::Str)
        && let Value::Str(s) = v
    {
        rt::push_bytes(&mut af.text, s.as_bytes());
        af.kind = AddKind::Str;
        return Ok(());
    }
    if matches!(af.kind, AddKind::Num)
        && let Value::Number(nv) = v
    {
        add_fold_push_num(af, &nv.text);
        return Ok(());
    }
    add_fold_push(af, clone_value(v))
}

pub(crate) fn add_fold_repeat_str(af: &mut AddFold, s: &str, count: u64) {
    if count == 0 {
        return;
    }
    af.kind = AddKind::Str;
    let slen = s.len() as u64;
    if slen == 0 {
        return;
    }
    let chunk_cap: u64 = 268_435_456;
    if slen == 1 {
        let b0 = s.as_bytes()[0];
        let mut rem = count;
        while rem > 0 {
            let step = if rem < chunk_cap { rem } else { chunk_cap };
            af.text.resize((af.text.len() as u64 + step) as usize, b0);
            rem -= step;
        }
        return;
    }
    if count <= chunk_cap / slen {
        bytes_reserve(&mut af.text, count * slen);
    }
    for _ in 0..count {
        rt::push_bytes(&mut af.text, s.as_bytes());
    }
}

pub(crate) fn add_fold_put_entry(sink: &mut EvalSink, key: &str, val: Value) -> Result<(), Fault> {
    if let Some(checked) = add_fold_check_depth(&mut sink.add_folds[0], val, 1)? {
        sink.add_folds[0].obj.set(key, checked);
        sink.add_folds[0].kind = AddKind::Obj;
    }
    sink.count = sink.count.saturating_add(1);
    Ok(())
}

#[inline]
pub(crate) fn single_obj_entry(ast: &Ast, id: NodeId) -> Option<(Option<NodeId>, NodeId)> {
    let Node::Object(entries) = &ast.nodes[id.raw as usize] else {
        return None;
    };
    if entries.len() != 1 {
        return None;
    }
    let k_expr: Option<NodeId> = match &entries[0].key {
        Key::Name(_) => None,
        Key::Expr(node) => Some(*node),
    };
    Some((k_expr, entries[0].value))
}

/// Evaluates a terminal single-output `[e]` or 1-entry `{k: v}` stage directly into a
/// `SinkMode.Add` accumulator, skipping the intermediate 1-element list or 1-entry object.
pub(crate) fn try_eval_into_add_sink(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    sink: &mut EvalSink,
) -> Result<bool, Fault> {
    if sink.add_folds.is_empty() {
        return Ok(false);
    }
    let kind = sink.add_folds[0].kind;
    if let Node::Array(Some(b)) = ast.nodes[id.raw as usize] {
        if !matches!(kind, AddKind::Empty | AddKind::List) || multiple(&ast.flow, b) {
            return Ok(false);
        }
        let got = eval_single_scratch(ast, b, input, &mut sink.add_folds[0].scratch)?;
        if let Some(elem) = got {
            if let Some(checked) = add_fold_check_depth(&mut sink.add_folds[0], elem, 1)? {
                sink.add_folds[0].list.push_grown(checked);
                sink.add_folds[0].kind = AddKind::List;
            }
        } else {
            sink.add_folds[0].kind = AddKind::List;
        }
        sink.count = sink.count.saturating_add(1);
        return Ok(true);
    }
    if !matches!(kind, AddKind::Empty | AddKind::Obj)
        || !matches!(ast.flow[id.raw as usize], Flow::Single)
    {
        return Ok(false);
    }
    let Some((k_expr, v_node)) = single_obj_entry(ast, id) else {
        return Ok(false);
    };
    match k_expr {
        None => {
            let Some(vv) = eval_single_scratch(ast, v_node, input, &mut sink.add_folds[0].scratch)?
            else {
                return Ok(true);
            };
            if let Node::Object(entries) = &ast.nodes[id.raw as usize]
                && let Key::Name(text) = &entries[0].key
            {
                add_fold_put_entry(sink, text, vv)?;
            } else {
                drop_value_iter(vv);
            }
            Ok(true)
        }
        Some(k_node) => {
            let Some(kv) = eval_single_scratch(ast, k_node, input, &mut sink.add_folds[0].scratch)?
            else {
                return Ok(true);
            };
            let vv_opt =
                match eval_single_scratch(ast, v_node, input, &mut sink.add_folds[0].scratch) {
                    Ok(v) => v,
                    Err(err) => {
                        drop_value_iter(kv);
                        return Err(err.clone());
                    }
                };
            let Some(vv) = vv_opt else {
                drop_value_iter(kv);
                return Ok(true);
            };
            let ks = match require_obj_key(kv) {
                Ok(v) => v,
                Err(err) => {
                    drop_value_iter(vv);
                    return Err(err);
                }
            };
            add_fold_put_entry(sink, &ks, vv)?;
            Ok(true)
        }
    }
}

pub(crate) fn add_fold_finish(ast: &mut Ast, af: AddFold) -> Result<Value, Fault> {
    let mut cur = af;
    if let Some(err) = std::mem::replace(&mut cur.depth_err, None) {
        add_fold_drain(&mut cur);
        return Err(err.clone());
    }
    if cur.max_depth_ub > ast.max_depth_ub {
        ast.max_depth_ub = cur.max_depth_ub;
    }
    if let Some(err) = std::mem::replace(&mut cur.err, None) {
        add_fold_drain(&mut cur);
        return Err(err);
    }
    drain_buf_iter(&mut cur.scratch);
    match cur.kind {
        AddKind::Empty | AddKind::Failed => Ok(Value::Null),
        AddKind::Num => Ok(add_fold_take_num(&mut cur)),
        AddKind::Str => Ok(Value::Str(bytes_into_str(std::mem::replace(
            &mut cur.text,
            Bytes::new(),
        )))),
        AddKind::List => Ok(Value::List(std::mem::replace(&mut cur.list, Vec::new()))),
        AddKind::Obj => Ok(std::mem::replace(&mut cur.obj, ObjAccum::new()).into_value()),
        AddKind::Other => Ok(std::mem::replace(&mut cur.other, Value::Null)),
    }
}

#[inline]
pub(crate) fn is_fused_array_add(ast: &Ast, left: NodeId, right: NodeId) -> bool {
    matches!(ast.nodes[left.raw as usize], Node::Array(_)) && is_add_call(ast, right)
}

#[inline]
pub(crate) fn array_body_of(ast: &Ast, id: NodeId) -> Option<NodeId> {
    match &ast.nodes[id.raw as usize] {
        Node::Array(body) => *body,
        _ => None,
    }
}

/// Evaluates `[body] | add` by streaming `body` directly into an [[AddFold]] without materializing
/// the outer array (or intermediate single-output `[e]` / 1-entry `{k: v}` values).
pub(crate) fn eval_array_add(
    ast: &mut Ast,
    body: Option<NodeId>,
    input: &Value,
) -> Result<Value, Fault> {
    let Some(b) = body else {
        return Ok(Value::Null);
    };
    let mut sink = sink_buf(Vec::new());
    sink.mode = SinkMode::Add;
    sink.add_folds.push_grown(AddFold {
        kind: AddKind::Empty,
        first_num: None,
        isum: 0,
        fsum: 0.0,
        num_is_float: false,
        text: Bytes::new(),
        list: Vec::new(),
        obj: ObjAccum::new(),
        other: Value::Null,
        scratch: Vec::new(),
        depth_err: None,
        err: None,
        max_depth_ub: 0,
    });
    let failed: Option<Fault> = {
        let _layer_51 = DiscardStdio::provide();

        match 'try_50: {
            match eval_stage_limited(ast, b, &no_conts(), 0, input, None, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_50 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err),
        }
    };
    let mut af = sink.add_folds.pop().expect("pop of an empty buffer");
    if let Some(err) = &failed {
        add_fold_drain(&mut af);
        return Err(err.clone());
    }
    add_fold_finish(ast, af)
}

pub(crate) fn ascii_case_into(
    input: &Value,
    down: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match input {
        Value::Str(value) => {
            if down {
                out.push_grown(Value::Str(rt::text::ascii_lower_str(value)));
                Ok(())
            } else {
                out.push_grown(Value::Str(rt::text::ascii_upper_str(value)));
                Ok(())
            }
        }
        _ => Err(runtime(if down {
            "ascii_downcase input must be a string"
        } else {
            "ascii_upcase input must be a string"
        })),
    }
}

/// `to_entries`: objects keep their written order; arrays number their elements.
pub(crate) fn entries_into(
    ast: &mut Ast,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut res: Vec<Value> = Vec::new();
    match input {
        Value::Object(JsonObj { keys, values, .. }) => {
            buf_reserve(&mut res, keys.len() as u64);
            for i in 0..keys.len() as u64 {
                res.push_grown(entry_obj(
                    Value::Str(keys[i as usize].clone()),
                    clone_value(&values[i as usize]),
                ));
            }
            out.push_grown(guard_container_depth(ast, Value::List(res), 2)?);
            Ok(())
        }
        Value::List(items) => {
            buf_reserve(&mut res, items.len() as u64);
            for i in 0..items.len() as u64 {
                res.push_grown(entry_obj(
                    Value::Number(Number { text: u64_text(i) }),
                    clone_value(&items[i as usize]),
                ));
            }
            out.push_grown(guard_container_depth(ast, Value::List(res), 2)?);
            Ok(())
        }
        other => Err(runtime(&rt::text(&[&describe(other), &" has no keys"]))),
    }
}

pub(crate) fn require_obj_key(mut key: Value) -> Result<Str, Fault> {
    match &mut key {
        Value::Str(text) => {
            let text = rt::deep::take(text);
            Ok(text)
        }
        other => {
            let other = rt::deep::take(other);
            let msg = rt::text(&[&"Cannot use ", &describe(&other), &" as object key"]);
            drop_value_iter(other);
            Err(runtime(&msg))
        }
    }
}

pub(crate) fn push_from_entry(acc: &mut ObjAccum, entry: &Value) -> Result<(), Fault> {
    fail_field(entry, "key")?;
    let key = entry_key(entry);
    let value = entry_value(entry);
    let text = match require_obj_key(key) {
        Ok(v) => v,
        Err(err) => {
            drop_value_iter(value);
            return Err(err);
        }
    };
    acc.set(&text, value);
    Ok(())
}

pub(crate) fn from_entries_items_into(
    items: &Vec<Value>,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let n: u64 = items.len() as u64;
    let mut acc: ObjAccum = ObjAccum::new();
    buf_reserve(&mut acc.keys, n);
    buf_reserve(&mut acc.values, n);
    for i in 0..items.len() as u64 {
        push_from_entry(&mut acc, &items[i as usize])?;
    }
    out.push_grown(acc.into_value());
    Ok(())
}

/// `from_entries`: matches jq's `map({(.key // .Key // .name // .Name): (if has("value") then
/// .value else .Value end)}) | add // {}` in O(N) via `ObjAccum`, supporting arrays and objects.
pub(crate) fn from_entries_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::List(items) => from_entries_items_into(items, out),
        Value::Object(JsonObj { values, .. }) => from_entries_items_into(values, out),
        other => fail_iterate(other),
    }
}

/// `.key // .Key // .name // .Name`: first truthy member among jq's accepted key names.
pub(crate) fn entry_key(v: &Value) -> Value {
    let k0: Value = object_get(v, "key");
    if truthy(&k0) {
        return k0;
    }
    let k1: Value = object_get(v, "Key");
    if truthy(&k1) {
        return k1;
    }
    let k2: Value = object_get(v, "name");
    if truthy(&k2) {
        return k2;
    }
    object_get(v, "Name")
}

/// `if has("value") then .value else .Value end`: an explicit `"value": null` wins over `"Value"`,
/// and an unrelated `""` key is never read.
pub(crate) fn entry_value(v: &Value) -> Value {
    match object_find(v, "value") {
        Some(value) => value,
        None => object_get(v, "Value"),
    }
}
