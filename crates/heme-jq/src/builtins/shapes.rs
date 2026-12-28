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

pub(crate) fn try_sort_canon_ints(items: &Vec<Value>, unique: bool) -> Option<Value> {
    let n: u64 = items.len() as u64;
    if n < 32 {
        return None;
    }
    let mut keys: Vec<u64> = Vec::with_capacity(n as usize);
    for i in 0..n {
        match &items[i as usize] {
            Value::Number(nv) => {
                match parse_canon_i64_key(nv.text.as_bytes(), 0, nv.text.len() as u64) {
                    Some(k) => keys.push_grown(k),
                    None => return None,
                }
            }
            _ => return None,
        }
    }
    rt::vec_::sort_u64(&mut keys);
    let mut out: Vec<Value> = Vec::new();
    buf_reserve(&mut out, n);
    for i in 0..n {
        let k: u64 = keys[i as usize];
        if unique && i > 0 && k == keys[(i - 1) as usize] {
            continue;
        }
        let iv: i64 = (k ^ 0x8000_0000_0000_0000) as i64;
        out.push_grown(Value::Number(Number { text: i64_text(iv) }));
    }
    Some(Value::List(out))
}

pub(crate) fn sort_and_dedup(items: Vec<Value>, unique: bool) -> Value {
    if let Some(fast) = try_sort_canon_ints(&items, unique) {
        return fast;
    }
    let mut v: Vec<Value> = items;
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
    let n: u64 = ranks.len() as u64;
    let mut starts: Vec<u64> = vec![0; (d + 1) as usize];
    for i in 0..n {
        let slot: u64 = rank_of_sorted[ranks[i as usize] as usize] + 1;
        starts[slot as usize] = starts[slot as usize] + 1;
    }
    for r in 0..d {
        starts[(r + 1) as usize] = starts[(r + 1) as usize] + starts[r as usize];
    }
    let mut order: Vec<u64> = vec![0; n as usize];
    let mut cursor: Vec<u64> = vec![0; d as usize];
    for r in 0..d {
        cursor[r as usize] = starts[r as usize];
    }
    for i in 0..n {
        let r: u64 = rank_of_sorted[ranks[i as usize] as usize];
        let at: u64 = cursor[r as usize];
        order[at as usize] = i;
        cursor[r as usize] = at + 1;
    }
    order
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
                    )?;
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
    buf_reserve(&mut keys, n);
    buf_reserve(&mut counts, n);
    let mut branched: bool = false;
    let mut made: Vec<Value> = Vec::new();
    for i in 0..n {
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
    )?;
    if matches!(mode, ByMode::Group) {
        let grouped = out.pop().expect("pop of an empty buffer");
        out.push_grown(guard_container_depth(ast, grouped, 1)?);
    };
    Ok(())
}

/// Emits `items` reordered into the ascending `order` permutation, as `sort_by`, `unique_by` and
/// `group_by` ask. The reorder is a cycle of bitwise swaps, and `same` compares two elements'
/// keys by their original indexes, so neither the array nor its members are copied.
pub(crate) fn by_order_into(
    items: Vec<Value>,
    order: &Vec<u64>,
    mode: ByMode,
    mut same: impl FnMut(u64, u64) -> bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut all: Vec<Value> = items;
    let n: u64 = all.len() as u64;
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
    if matches!(mode, ByMode::Sort) {
        out.push_grown(Value::List(all));
        return Ok(());
    }
    // `pop` hands the elements over in ascending key order once the buffer is reversed.
    reverse_buf(&mut all);
    let mut res: Vec<Value> = Vec::new();
    let mut cur: Vec<Value> = Vec::new();
    if matches!(mode, ByMode::Unique) {
        buf_reserve(&mut res, n);
    }
    let mut prev: u64 = 0;
    let mut k: u64 = 0;
    while k < n {
        // Reverse first, so `pop` hands the elements over in ascending key order.
        let at: u64 = order[k as usize];
        let v: Value = all.pop().expect("pop of an empty buffer");
        let joins: bool = k > 0 && same(prev, at);
        if matches!(mode, ByMode::Unique) {
            if !joins {
                res.push_grown(v);
            }
        } else {
            if !joins {
                if k > 0 {
                    res.push_grown(Value::List(cur));
                }
                cur = Vec::new();
            }
            cur.push_grown(v);
        }
        prev = at;
        k = k + 1;
    }
    if matches!(mode, ByMode::Group) {
        res.push_grown(Value::List(cur));
    }
    out.push_grown(Value::List(res));
    Ok(())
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
                            &items[first as usize],
                            &items[i as usize],
                            "added",
                        ));
                    }
                }
            }
            let mut buf_out: Bytes = Bytes::with_capacity(total as usize);
            rt::push_bytes(&mut buf_out, av.as_bytes());
            for i in second..n {
                if let Value::Str(bv) = &items[i as usize] {
                    rt::push_bytes(&mut buf_out, bv.as_bytes());
                }
            }
            let joined: Str = if buf_out.len() <= 23 {
                bytes_to_str(&buf_out).unwrap_or_default()
            } else {
                rt::bytes_into_str(buf_out).unwrap_or_default()
            };
            out.push_grown(Value::Str(joined));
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
                        return Err(arithmetic_fault(
                            &items[first as usize],
                            &items[i as usize],
                            "added",
                        ));
                    }
                }
            }
            let mut res: Vec<Value> = Vec::new();
            buf_reserve(&mut res, total);
            for k in 0..ai.len() as u64 {
                res.push_grown(clone_value(&ai[k as usize]));
            }
            for i in second..n {
                if let Value::List(bi) = &items[i as usize] {
                    for k in 0..bi.len() as u64 {
                        res.push_grown(clone_value(&bi[k as usize]));
                    }
                }
            }
            out.push_grown(Value::List(res));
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
                    _ => {
                        return Err(arithmetic_fault(
                            &acc.into_value(),
                            &items[i as usize],
                            "added",
                        ));
                    }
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
    let end_41__ = 'defer_41: {
        let conts: Vec<Cont> = vec![Cont {
            id: arg,
            env: ast.cur,
            kind: ContKind::Add(slot),
        }];
        let mut sink = sink_buf(Vec::new());
        let failed: Option<Fault> = {
            let _layer_43 = DiscardStdio::provide();

            match 'try_42: {
                match eval_stage_limited(ast, arg, &conts, 0, input, None, &mut sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_42 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(err) => Some(err),
            }
        };
        if let Some(err) = &failed {
            Fold::drain_iter(&mut ast.folds[slot as usize]);
            break 'defer_41 Err(err.clone());
        }
        out.push_grown(match end_fold(ast, slot) {
            Ok(v) => v,
            Err(e) => break 'defer_41 Err(e),
        });
        Ok(())
    };
    ast.folds.truncate(slot as usize);
    end_41__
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

pub(crate) fn from_entries_items_into(
    items: &Vec<Value>,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let n: u64 = items.len() as u64;
    let mut acc: ObjAccum = ObjAccum::new();
    buf_reserve(&mut acc.keys, n);
    buf_reserve(&mut acc.values, n);
    for i in 0..items.len() as u64 {
        let entry = &items[i as usize];
        fail_field(entry, "key")?;
        let key: Value = entry_key(entry);
        let value: Value = entry_value(entry);
        match &key {
            Value::Str(text) => acc.set(text, value),
            _ => {
                return Err(runtime(&rt::text(&[
                    &"Cannot use ",
                    &describe(&key),
                    &" as object key",
                ])));
            }
        }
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
