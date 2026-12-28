//! `apps/bjq/format.blood`.
use crate::*;

/// How a value is written out: `compact` is `-c`, `sorted` is `-S`, `zero` is `--raw-output0`
/// (every value ends with a NUL instead of a newline, and fast plans stand aside), and `indent`/
/// `tab` are `--indent N` / `--tab` — jq's two-space default unless one of those was given.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Format {
    pub compact: bool,
    pub sorted: bool,
    pub zero: bool,
    pub indent: u64,
    pub tab: bool,
    pub ascii: bool,
    pub color: bool,
    pub seq: bool,
}

/// The output contract is identical for generator continuations and owned
/// single-result plans. Raw strings bypass both the palette and the RS prefix.
pub(crate) fn write_result(
    out: &mut Bytes,
    v: &Value,
    f: Format,
    style: EmitStyle,
) -> Result<(), Fault> {
    if let Value::Str(value) = v
        && !matches!(style, EmitStyle::Json)
    {
        if f.ascii {
            rt::json::push_str_with(
                out,
                value,
                PutStrOptions {
                    escape_del: true,
                    escape_non_ascii: true,
                },
            );
        } else {
            if f.zero
                && rt::bytes::find_byte(value.as_bytes(), 0, value.len() as u64, 0)
                    < value.len() as u64
            {
                return Err(runtime(
                    "Cannot dump a string containing NUL with --raw-output0 option",
                ));
            }
            rt::push_bytes(out, value.as_bytes());
        }
    } else {
        if f.seq {
            rt::push_byte(out, 30);
        }
        render(v, f, 0, out);
    }
    if f.zero {
        rt::push_byte(out, 0);
    } else if !matches!(style, EmitStyle::Join) {
        rt::push_byte(out, b'\n');
    };
    Ok(())
}

/// Renders an owned output value without cloning deep trees and drops it iteratively.
pub(crate) fn write_result_owned(
    out: &mut Bytes,
    v: Value,
    f: Format,
    style: EmitStyle,
) -> Result<bool, Fault> {
    let is_true = truthy(&v);
    if !has_depth_at_least(&v, FAST_WALK_DEPTH) {
        write_result(out, &v, f, style)?;
        return Ok(is_true);
    }
    if f.seq {
        rt::push_byte(out, 30);
    }
    render_owned(v, f, 0, out);
    if f.zero {
        rt::push_byte(out, 0);
    } else if !matches!(style, EmitStyle::Join) {
        rt::push_byte(out, b'\n');
    }
    Ok(is_true)
}

pub(crate) const RESET_COLOR: &str = "\u{1b}[0m";

pub(crate) const CONTAINER_COLOR: &str = "\u{1b}[1;39m";

pub(crate) fn print_string(out: &mut Bytes, text: &str, ascii: bool) {
    rt::json::push_str_with(
        out,
        text,
        PutStrOptions {
            escape_del: true,
            escape_non_ascii: ascii,
        },
    );
}

/// The two-space indentation width jq's pretty printer uses when neither flag was given.
pub(crate) const INDENT: u64 = 2;

#[inline]
pub(crate) fn render_member_prefix(
    k: &str,
    f: Format,
    child_indent: u64,
    first: bool,
    out: &mut Bytes,
) {
    if !first {
        if f.compact {
            rt::push_byte(out, b',');
        } else {
            push_comma_indent(out, child_indent, f);
        }
    }
    if f.color {
        rt::push_bytes(out, "\u{1b}[0m\u{1b}[1;34m".as_bytes());
    }
    print_string(out, k, f.ascii);
    if f.color {
        rt::push_bytes(out, RESET_COLOR.as_bytes());
        rt::push_bytes(out, CONTAINER_COLOR.as_bytes());
    }
    if f.compact {
        rt::push_byte(out, b':');
    } else {
        rt::push_bytes(out, ": ".as_bytes());
    }
    if f.color {
        rt::push_bytes(out, RESET_COLOR.as_bytes());
    }
}

#[inline]
pub(crate) fn render_member_at(
    k: &str,
    val: &Value,
    f: Format,
    child_indent: u64,
    depth: u64,
    first: bool,
    out: &mut Bytes,
) {
    render_member_prefix(k, f, child_indent, first, out);
    render_at(val, f, child_indent, depth, out);
    if f.color {
        rt::push_bytes(out, CONTAINER_COLOR.as_bytes());
    }
}

#[derive(Debug)]
pub(crate) struct RenderListFrame {
    pub items: Vec<Value>,
    pub at: u64,
    pub indent: u64,
}

#[derive(Debug)]
pub(crate) struct RenderObjFrame {
    pub keys: Vec<Str>,
    pub values: Vec<Value>,
    pub order: Option<Vec<u64>>,
    pub at: u64,
    pub indent: u64,
}

#[derive(Debug)]
pub(crate) enum RenderFrame {
    List(RenderListFrame),
    Obj(RenderObjFrame),
}

pub(crate) fn render_owned(root: Value, f: Format, base_indent: u64, out: &mut Bytes) {
    let mut stack: Vec<RenderFrame> = Vec::new();
    let mut cur = root;
    let mut indent = base_indent;
    loop {
        if f.color {
            rt::push_bytes(
                out,
                (match cur {
                    Value::Null => "\u{1b}[0;90m",
                    Value::Str(_) => "\u{1b}[0;32m",
                    Value::List(_) | Value::Object(_) => CONTAINER_COLOR,
                    _ => "\u{1b}[0;39m",
                })
                .as_bytes(),
            );
        }
        let child_opt: Option<Value> = match &mut cur {
            Value::Null => {
                rt::push_bytes(out, "null".as_bytes());
                None
            }
            Value::Bool(value) => {
                let value = *value;
                rt::push_bytes(out, (if value { "true" } else { "false" }).as_bytes());
                None
            }
            Value::Number(value) => {
                let value = rt::deep::take(value);
                push_number_text(out, &value.text);
                None
            }
            Value::Str(value) => {
                let value = rt::deep::take(value);
                print_string(out, &value, f.ascii);
                None
            }
            Value::List(items) => {
                let items = rt::deep::take(items);
                if items.is_empty() {
                    rt::push_bytes(out, "[]".as_bytes());
                    None
                } else {
                    let next_indent = indent + 1;
                    if f.compact {
                        rt::push_byte(out, b'[');
                    } else {
                        push_open_arr_indent(out, next_indent, f);
                    }
                    let mut b = items;
                    let first = take_slot_null(&mut b, 0);
                    stack.push_grown(RenderFrame::List(RenderListFrame {
                        items: b,
                        at: 1,
                        indent,
                    }));
                    indent = next_indent;
                    Some(first)
                }
            }
            Value::Object(obj) => {
                let obj = rt::deep::take(obj);
                if obj.keys.is_empty() {
                    rt::push_bytes(out, "{}".as_bytes());
                    None
                } else {
                    let next_indent = indent + 1;
                    if f.compact {
                        rt::push_byte(out, b'{');
                    } else {
                        push_open_obj_indent(out, next_indent, f);
                    }
                    let ks = obj.keys;
                    let mut vs = obj.values;
                    let order: Option<Vec<u64>> = if f.sorted {
                        Some(sorted_order(&ks))
                    } else {
                        None
                    };
                    let idx0 = match &order {
                        Some(ord) => ord[0],
                        None => 0,
                    };
                    render_member_prefix(&ks[idx0 as usize], f, next_indent, true, out);
                    let first = take_slot_null(&mut vs, idx0);
                    stack.push_grown(RenderFrame::Obj(RenderObjFrame {
                        keys: ks,
                        values: vs,
                        order,
                        at: 1,
                        indent,
                    }));
                    indent = next_indent;
                    Some(first)
                }
            }
        };
        if let Some(next) = child_opt {
            cur = next;
            continue;
        }
        cur = Value::Null;
        if f.color {
            rt::push_bytes(out, RESET_COLOR.as_bytes());
        }
        let mut stepped = false;
        while !stack.is_empty() {
            if f.color {
                rt::push_bytes(out, CONTAINER_COLOR.as_bytes());
            }
            let top = stack.pop().expect("pop of an empty buffer");
            match top {
                RenderFrame::List(lf) => {
                    let mut b = lf.items;
                    let at = lf.at;
                    let parent_indent = lf.indent;
                    if at < b.len() as u64 {
                        let next_indent = parent_indent + 1;
                        if f.compact {
                            rt::push_byte(out, b',');
                        } else {
                            push_comma_indent(out, next_indent, f);
                        }
                        let next = take_slot_null(&mut b, at);
                        stack.push_grown(RenderFrame::List(RenderListFrame {
                            items: b,
                            at: at + 1,
                            indent: parent_indent,
                        }));
                        cur = next;
                        indent = next_indent;
                        stepped = true;
                        break;
                    }
                    if !f.compact {
                        push_nl_indent(out, parent_indent, f);
                    }
                    if f.color {
                        rt::push_bytes(out, CONTAINER_COLOR.as_bytes());
                    }
                    rt::push_byte(out, b']');
                    if f.color {
                        rt::push_bytes(out, RESET_COLOR.as_bytes());
                    }
                }
                RenderFrame::Obj(of) => {
                    let ks = of.keys;
                    let mut vs = of.values;
                    let order = of.order;
                    let at = of.at;
                    let parent_indent = of.indent;
                    if at < ks.len() as u64 {
                        let next_indent = parent_indent + 1;
                        let idx = match &order {
                            Some(ord) => ord[at as usize],
                            None => at,
                        };
                        render_member_prefix(&ks[idx as usize], f, next_indent, false, out);
                        let next = take_slot_null(&mut vs, idx);
                        stack.push_grown(RenderFrame::Obj(RenderObjFrame {
                            keys: ks,
                            values: vs,
                            order,
                            at: at + 1,
                            indent: parent_indent,
                        }));
                        cur = next;
                        indent = next_indent;
                        stepped = true;
                        break;
                    }
                    if !f.compact {
                        push_nl_indent(out, parent_indent, f);
                    }
                    if f.color {
                        rt::push_bytes(out, CONTAINER_COLOR.as_bytes());
                    }
                    rt::push_byte(out, b'}');
                    if f.color {
                        rt::push_bytes(out, RESET_COLOR.as_bytes());
                    }
                }
            }
        }
        if !stepped {
            return;
        }
    }
}

pub(crate) fn render_at(v: &Value, f: Format, indent: u64, depth: u64, out: &mut Bytes) {
    if depth >= FAST_WALK_DEPTH {
        render_owned(clone_value(v), f, indent, out);
        return;
    }
    if f.color {
        rt::push_bytes(
            out,
            (match v {
                Value::Null => "\u{1b}[0;90m",
                Value::Str(_) => "\u{1b}[0;32m",
                Value::List(_) | Value::Object(_) => CONTAINER_COLOR,
                _ => "\u{1b}[0;39m",
            })
            .as_bytes(),
        );
    }
    match v {
        Value::Null => rt::push_bytes(out, "null".as_bytes()),
        Value::Bool(value) => {
            rt::push_bytes(out, (if *value { "true" } else { "false" }).as_bytes())
        }
        Value::Number(value) => push_number_text(out, &value.text),
        Value::Str(value) => print_string(out, value, f.ascii),
        Value::List(items) => {
            if items.is_empty() {
                rt::push_bytes(out, "[]".as_bytes());
                if f.color {
                    rt::push_bytes(out, RESET_COLOR.as_bytes());
                }
                return;
            }
            let next_indent: u64 = indent + 1;
            if f.compact {
                rt::push_byte(out, b'[');
            } else {
                push_open_arr_indent(out, next_indent, f);
            }
            for i in 0..items.len() as u64 {
                if i > 0 {
                    if f.compact {
                        rt::push_byte(out, b',');
                    } else {
                        push_comma_indent(out, next_indent, f);
                    }
                }
                render_at(&items[i as usize], f, next_indent, depth + 1, out);
                if f.color {
                    rt::push_bytes(out, CONTAINER_COLOR.as_bytes());
                }
            }
            if !f.compact {
                push_nl_indent(out, indent, f);
            }
            if f.color {
                rt::push_bytes(out, CONTAINER_COLOR.as_bytes());
            }
            rt::push_byte(out, b']');
        }
        Value::Object(JsonObj { keys, values, .. }) => {
            if keys.is_empty() {
                rt::push_bytes(out, "{}".as_bytes());
                if f.color {
                    rt::push_bytes(out, RESET_COLOR.as_bytes());
                }
                return;
            }
            let next_indent: u64 = indent + 1;
            if f.compact {
                rt::push_byte(out, b'{');
            } else {
                push_open_obj_indent(out, next_indent, f);
            }
            if f.sorted {
                let kn: u64 = keys.len() as u64;
                let mut ord: [u64; 32] = [0u64; 32];
                let big: Vec<u64> = if kn <= 32 {
                    Vec::new()
                } else {
                    sorted_order(keys)
                };
                if kn <= 32 {
                    for i in 0..kn {
                        let ki = &keys[i as usize];
                        let mut j: u64 = i;
                        while j > 0
                            && matches!(
                                rt::text::cmp(&keys[ord[(j - 1) as usize] as usize], ki),
                                Ordering::Greater
                            )
                        {
                            ord[j as usize] = ord[(j - 1) as usize];
                            j -= 1;
                        }
                        ord[j as usize] = i;
                    }
                }
                for i in 0..kn {
                    let at: u64 = if kn <= 32 {
                        ord[i as usize]
                    } else {
                        big[i as usize]
                    };
                    render_member_at(
                        &keys[at as usize],
                        &values[at as usize],
                        f,
                        next_indent,
                        depth + 1,
                        i == 0,
                        out,
                    );
                }
            } else {
                for i in 0..keys.len() as u64 {
                    render_member_at(
                        &keys[i as usize],
                        &values[i as usize],
                        f,
                        next_indent,
                        depth + 1,
                        i == 0,
                        out,
                    );
                }
            }
            if !f.compact {
                push_nl_indent(out, indent, f);
            }
            if f.color {
                rt::push_bytes(out, CONTAINER_COLOR.as_bytes());
            }
            rt::push_byte(out, b'}');
        }
    }
    if f.color {
        rt::push_bytes(out, RESET_COLOR.as_bytes());
    }
}

/// Appends `v` as JSON, the way jq writes it: pretty with two spaces unless `f.compact`, and
/// objects' keys in codepoint order when `f.sorted`. No trailing newline.
pub(crate) fn render(v: &Value, f: Format, indent: u64, out: &mut Bytes) {
    render_at(v, f, indent, 0, out);
}

pub(crate) const SPACES64: [u8; 64] =
    *b"                                                                ";

pub(crate) const COMMA_NL_SPACES: [u8; 66] =
    *b",\n                                                                ";

pub(crate) const OPEN_OBJ_SPACES: [u8; 66] =
    *b"{\n                                                                ";

pub(crate) const OPEN_ARR_SPACES: [u8; 66] =
    *b"[\n                                                                ";

pub(crate) const NL_SPACES: [u8; 65] =
    *b"\n                                                                ";

/// The layout the byte-splicing fast paths write: jq's two-space pretty printer.
#[inline(always)]
pub(crate) fn plain_format() -> Format {
    Format {
        compact: false,
        sorted: false,
        zero: false,
        indent: 2,
        tab: false,
        ascii: false,
        color: false,
        seq: false,
    }
}

/// One level of indentation: `f.tab` writes a tab per level (`--tab`), everything else writes
/// `f.indent` spaces (`--indent N`; 2 is jq's default).
#[inline]
pub(crate) fn push_indent(out: &mut Bytes, level: u64, f: Format) {
    if f.tab {
        for _i in 0..level {
            rt::push_byte(out, 9);
        }
        return;
    }
    let mut rem: u64 = level * f.indent;
    while rem >= 64 {
        rt::push_bytes(out, &SPACES64);
        rem -= 64;
    }
    if rem > 0 {
        rt::push_bytes(out, &SPACES64[..rem as usize]);
    }
}

/// Whether the two-space slices below can write this level's indentation in one store.
#[inline(always)]
pub(crate) fn plain_indent(f: Format) -> bool {
    !f.tab && f.indent == INDENT
}

#[inline(always)]
pub(crate) fn push_comma_indent(out: &mut Bytes, level: u64, f: Format) {
    let spaces: u64 = level * INDENT;
    if plain_indent(f) && spaces <= 64 {
        rt::push_bytes(out, &COMMA_NL_SPACES[..(2 + spaces) as usize]);
    } else {
        rt::push_bytes(out, b",\n");
        push_indent(out, level, f);
    }
}

#[inline(always)]
pub(crate) fn push_open_obj_indent(out: &mut Bytes, level: u64, f: Format) {
    let spaces: u64 = level * INDENT;
    if plain_indent(f) && spaces <= 64 {
        rt::push_bytes(out, &OPEN_OBJ_SPACES[..(2 + spaces) as usize]);
    } else {
        rt::push_bytes(out, b"{\n");
        push_indent(out, level, f);
    }
}

#[inline(always)]
pub(crate) fn push_open_arr_indent(out: &mut Bytes, level: u64, f: Format) {
    let spaces: u64 = level * INDENT;
    if plain_indent(f) && spaces <= 64 {
        rt::push_bytes(out, &OPEN_ARR_SPACES[..(2 + spaces) as usize]);
    } else {
        rt::push_bytes(out, b"[\n");
        push_indent(out, level, f);
    }
}

#[inline(always)]
pub(crate) fn push_nl_indent(out: &mut Bytes, level: u64, f: Format) {
    let spaces: u64 = level * INDENT;
    if plain_indent(f) && spaces <= 64 {
        rt::push_bytes(out, &NL_SPACES[..(1 + spaces) as usize]);
    } else {
        rt::push_byte(out, b'\n');
        push_indent(out, level, f);
    }
}

pub(crate) fn natural_order(n: u64) -> Vec<u64> {
    let mut order: Vec<u64> = Vec::with_capacity(n as usize);
    for i in 0..n {
        order.push_grown(i);
    }
    order
}

/// Indices into an object's member list, by key in codepoint order: UTF-8 bytes compare the
/// same way, so `std.text.cmp` decides it.
pub(crate) fn sorted_order(keys: &Vec<Str>) -> Vec<u64> {
    let mut order: Vec<u64> = natural_order(keys.len() as u64);
    rt::sure(rt::vec_::sort_by(
        &mut order,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            Ok(rt::text::cmp(&keys[a as usize], &keys[b as usize]))
        },
    ));
    order
}

/// `s` as a JSON string, escaping DEL (`0x7f`) as `\u007f` so every byte matches jq 1.7.
#[inline]
pub(crate) fn push_json_str(out: &mut Bytes, s: &str) {
    rt::json::push_str_with(
        out,
        s,
        PutStrOptions {
            escape_del: true,
            escape_non_ascii: false,
        },
    );
}

/// jq's decNumber exponent limits: literals past `DECNUM_MAX_EXP` saturate to `DBL_MAX`, and
/// literals below `DECNUM_ETINY` round half-up / underflow to `(-)0E-1147483646`, matching jq 1.7.
pub(crate) const DECNUM_MAX_EXP: i64 = 999_999_999;

pub(crate) const DECNUM_ETINY: i64 = -1_147_483_646;

pub(crate) const EXP_ACC_CAP: i64 = 100_000_000_000_000;

/// Whether a raw JSON number literal needs decNumber re-layout: either it carries an exponent
/// (`e`/`E`) or it is a tiny plain fraction `(-)0.000000...` with at least 7 fractional digits
/// (adjusted exponent `< -6`, so `0.0000001` writes `1E-7` and `0.0000000` writes `0E-7`).
#[inline]
pub(crate) fn is_tiny_plain_frac(data: &[u8], start: u64, end: u64) -> bool {
    if start >= end {
        return false;
    }
    let p: u64 = if data[start as usize] == b'-' {
        start + 1
    } else {
        start
    };
    if end - p < 9 || data[p as usize] != b'0' || data[(p + 1) as usize] != b'.' {
        return false;
    }
    data[(p + 2) as usize] == b'0'
        && data[(p + 3) as usize] == b'0'
        && data[(p + 4) as usize] == b'0'
        && data[(p + 5) as usize] == b'0'
        && data[(p + 6) as usize] == b'0'
        && data[(p + 7) as usize] == b'0'
}

#[inline]
pub(crate) fn needs_dec_reformat(data: &[u8], start: u64, end: u64) -> bool {
    // A valid exponent needs at least one digit on each side of its marker.
    if end - start < 3 {
        return false;
    }
    is_tiny_plain_frac(data, start, end)
        || rt::bytes::find_byte2(data, start + 1, end - 1, b'e', b'E') < end - 1
}

#[derive(Debug)]
pub(crate) struct SciNum {
    pub digits: Str,
    pub decpt: i64,
    pub neg_exp: bool,
    pub exp_overflow: bool,
}

/// Parses unsigned decimal digits and optional `e`/`E` exponent starting at `start`, normalizing
/// leading zeros (and trailing zeros when `trim_trailing` is true) without repeated clones.
pub(crate) fn parse_sci(data: &[u8], start: u64, trim_trailing: bool) -> SciNum {
    let mut i: u64 = start;
    let mut raw: Bytes = Bytes::with_capacity((data.len() as u64 - start) as usize);
    let mut int_len: u64 = 0;
    let mut seen_point: bool = false;
    while i < data.len() as u64 {
        let c: u8 = data[i as usize];
        if is_digit(c) {
            rt::push_byte(&mut raw, c);
            if !seen_point {
                int_len += 1;
            }
        } else if c == b'.' {
            seen_point = true;
        } else {
            break;
        }
        i += 1;
    }
    let raw_str: Str = rt::bytes_into_str(raw).unwrap_or_else(|_| Str::lit("0"));
    let mut neg_exp: bool = false;
    let mut exp_overflow: bool = false;
    let mut exp: i64 = 0;
    if i < data.len() as u64 && (data[i as usize] == b'e' || data[i as usize] == b'E') {
        i += 1;
        if i < data.len() as u64 && (data[i as usize] == b'+' || data[i as usize] == b'-') {
            neg_exp = data[i as usize] == b'-';
            i += 1;
        }
        let mut v: i64 = 0;
        while i < data.len() as u64 && is_digit(data[i as usize]) {
            let d: i64 = (data[i as usize] - b'0') as i64;
            if v >= EXP_ACC_CAP {
                exp_overflow = true;
            } else {
                v = v * 10 + d;
            }
            i += 1;
        }
        exp = if neg_exp { -v } else { v };
    }
    let mut hi: u64 = raw_str.len() as u64;
    if trim_trailing {
        while hi > 1 && raw_str.as_bytes()[(hi - 1) as usize] == b'0' {
            hi -= 1;
        }
    }
    let mut lo: u64 = 0;
    while lo + 1 < hi && raw_str.as_bytes()[lo as usize] == b'0' {
        lo += 1;
    }
    let digits: Str = if lo == 0 && hi == raw_str.len() as u64 {
        raw_str
    } else {
        Str::from(&raw_str[lo as usize..hi as usize])
    };
    let decpt: i64 = int_len as i64 - lo as i64 + exp;
    SciNum {
        digits,
        decpt,
        neg_exp,
        exp_overflow,
    }
}

pub(crate) fn push_sci(out: &mut Bytes, neg: bool, digits: &str, exp_char: u8, e: i64, pad: bool) {
    if neg {
        rt::push_byte(out, b'-');
    }
    rt::push_bytes(out, (&digits[..1]).as_bytes());
    if digits.len() > 1 {
        rt::push_byte(out, b'.');
        rt::push_bytes(out, (&digits[1..digits.len()]).as_bytes());
    }
    rt::push_byte(out, exp_char);
    push_signed_exponent(out, e, pad);
}

/// Rounds `digits` half-up to `keep` leading digits (`1 <= keep < digits.len`), returning the
/// rounded digits and the updated `decpt` (incremented by 1 on all-9 carry).
pub(crate) fn round_half_up_digits(
    digits: &str,
    keep: u64,
    decpt: i64,
    out_decpt: &mut i64,
) -> Str {
    if digits.as_bytes()[keep as usize] < b'5' {
        *out_decpt = decpt;
        return Str::from(&digits[..keep as usize]);
    }
    let mut pos: u64 = keep;
    while pos > 0 && digits.as_bytes()[(pos - 1) as usize] == b'9' {
        pos -= 1;
    }
    let mut rounded: Bytes = Bytes::with_capacity((keep + 1) as usize);
    if pos == 0 {
        rt::push_byte(&mut rounded, b'1');
        for _ in 0..keep {
            rt::push_byte(&mut rounded, b'0');
        }
        *out_decpt = decpt + 1;
        bytes_to_str(&rounded).unwrap_or_else(|_| Str::lit("1"))
    } else {
        rt::push_bytes(&mut rounded, (&digits[..(pos - 1) as usize]).as_bytes());
        rt::push_byte(&mut rounded, digits.as_bytes()[(pos - 1) as usize] + 1);
        for _ in pos..keep {
            rt::push_byte(&mut rounded, b'0');
        }
        *out_decpt = decpt;
        bytes_to_str(&rounded).unwrap_or_else(|_| Str::lit("0"))
    }
}

/// Emits subnormal / underflowed negative-exponent numbers using jq's `decNumber` `DECNUM_ETINY`
/// and `DEC_ROUND_HALF_UP` rules.
pub(crate) fn push_underflow_sci(
    out: &mut Bytes,
    neg: bool,
    digits: &str,
    decpt: i64,
    drop: i64,
    all_zero: bool,
) {
    let n: i64 = digits.len() as u64 as i64;
    if all_zero || drop > n {
        push_sci(out, neg, "0", b'E', DECNUM_ETINY, false);
        return;
    }
    if drop == n {
        let d0: &str = if digits.as_bytes()[0] >= b'5' {
            "1"
        } else {
            "0"
        };
        push_sci(out, neg, d0, b'E', DECNUM_ETINY, false);
        return;
    }
    let keep: u64 = (n - drop) as u64;
    let mut new_decpt: i64 = decpt;
    let rounded: Str = round_half_up_digits(digits, keep, decpt, &mut new_decpt);
    push_sci(out, neg, &rounded, b'E', new_decpt - 1, false);
}

#[derive(Debug)]
pub(crate) enum DirectNum {
    Slice(u64),
    Lit(Str),
    Reformat,
}

/// Classifies a stored number's bytes without decNumber reformatting when it is a computed
/// (`+`-prefixed) number, a `NaN`/`inf` sentinel, or an already-canonical literal.
#[inline]
pub(crate) fn classify_direct_number(data: &[u8]) -> DirectNum {
    if !data.is_empty() && data[0] == b'+' {
        if rt::bytes::eq(data, b"+nan") {
            return DirectNum::Lit(Str::lit("null"));
        }
        if rt::bytes::eq(data, b"+inf") {
            return DirectNum::Lit(Str::lit("1.7976931348623157e+308"));
        }
        if rt::bytes::eq(data, b"+-inf") {
            return DirectNum::Lit(Str::lit("-1.7976931348623157e+308"));
        }
        return DirectNum::Slice(1);
    }
    if rt::bytes::eq(data, b"NaN") {
        return DirectNum::Lit(Str::lit("null"));
    }
    if !needs_dec_reformat(data, 0, data.len() as u64) {
        return DirectNum::Slice(0);
    }
    DirectNum::Reformat
}

pub(crate) fn format_prefixed_value_str(prefix_s: &str, val: &Value) -> Str {
    match val {
        Value::Str(sv) => return rt::str_concat(prefix_s, sv),
        Value::Number(nv) => {
            let t = &nv.text;
            match classify_direct_number(t.as_bytes()) {
                DirectNum::Lit(s) => return rt::str_concat(prefix_s, &s),
                DirectNum::Slice(off) => {
                    return rt::str_concat(prefix_s, &t[off as usize..t.len()]);
                }
                DirectNum::Reformat => {}
            }
        }
        _ => {}
    }
    let mut b = Bytes::with_capacity(prefix_s.len() + 24);
    rt::push_bytes(&mut b, prefix_s.as_bytes());
    render(
        val,
        Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        },
        0,
        &mut b,
    );
    bytes_to_str(&b).unwrap_or_default()
}

/// A number exactly as the input wrote it, except when decNumber re-lays it out (`1.10e2` ->
/// `110`, `1e-7` -> `1E-7`, `0.0000001` -> `1E-7`, `0.0000000` -> `0E-7`).
pub(crate) fn push_number_bytes(out: &mut Bytes, data: &[u8]) {
    match classify_direct_number(data) {
        DirectNum::Lit(s) => {
            rt::push_bytes(out, s.as_bytes());
            return;
        }
        DirectNum::Slice(off) => {
            rt::push_bytes(out, &data[off as usize..data.len()]);
            return;
        }
        DirectNum::Reformat => {}
    }
    let neg: bool = data[0] == b'-';
    let sci: SciNum = parse_sci(data, if neg { 1 } else { 0 }, false);
    let all_zero: bool = sci.digits.len() == 1 && sci.digits.as_bytes()[0] == b'0';
    if !sci.neg_exp && (sci.exp_overflow || sci.decpt - 1 > DECNUM_MAX_EXP) {
        if !all_zero {
            rt::push_bytes(
                out,
                (if neg {
                    "-1.7976931348623157e+308"
                } else {
                    "1.7976931348623157e+308"
                })
                .as_bytes(),
            );
            return;
        }
        push_sci(out, neg, &sci.digits, b'E', DECNUM_MAX_EXP, false);
        return;
    }
    let n: i64 = sci.digits.len() as u64 as i64;
    if sci.neg_exp && sci.exp_overflow {
        push_sci(out, neg, "0", b'E', DECNUM_ETINY, false);
        return;
    }
    let lsd_exp: i64 = sci.decpt - n;
    if lsd_exp < DECNUM_ETINY {
        push_underflow_sci(
            out,
            neg,
            &sci.digits,
            sci.decpt,
            DECNUM_ETINY - lsd_exp,
            all_zero,
        );
        return;
    }
    if lsd_exp > 0 || sci.decpt - 1 < -6 {
        push_sci(out, neg, &sci.digits, b'E', sci.decpt - 1, false);
    } else {
        push_plain(out, neg, &sci.digits, sci.decpt);
    }
}

pub(crate) fn push_number_text(out: &mut Bytes, text: &str) {
    push_number_bytes(out, text.as_bytes());
}

/// A computed number (an arithmetic result) as jq writes a double: the shortest digits that
/// read back exactly, laid out by `jvp_dtoa_fmt`'s rule, with jq's lowercase `e` and at least
/// two exponent digits. Infinity comes out as the largest finite double, which is what jq's
/// decimal arithmetic answers.
pub(crate) fn push_double(out: &mut Bytes, x: f64) {
    if x.is_nan() {
        rt::push_bytes(out, "null".as_bytes());
        return;
    }
    if x == 1.0 / 0.0 {
        rt::push_bytes(out, "1.7976931348623157e+308".as_bytes());
        return;
    }
    if x == -1.0 / 0.0 {
        rt::push_bytes(out, "-1.7976931348623157e+308".as_bytes());
        return;
    }
    let neg: bool = x.to_bits() >> 63 == 1;
    if x == 0.0 {
        rt::push_bytes(out, (if neg { "-0" } else { "0" }).as_bytes());
        return;
    }
    if x >= -999_999_999_999_999.0 && x <= 999_999_999_999_999.0 {
        let iv: i64 = x as i64;
        if iv as f64 == x {
            rt::bytes::bytes_::push_i64(out, iv);
            return;
        }
    }
    let ax: f64 = x.abs();
    if ax >= 0.0001 && ax < 1e16 {
        if neg {
            rt::push_byte(out, b'-');
        }
        let mut s: Str = Str::new();
        rt::text::push_f64_shortest_compact(&mut s, ax);
        rt::push_bytes(out, s.as_bytes());
        return;
    }
    let mut s: Str = Str::new();
    rt::text::push_f64_shortest(&mut s, ax);
    let sci: SciNum = parse_sci(s.as_bytes(), 0, true);
    let nd: i64 = sci.digits.len() as u64 as i64;
    if sci.decpt <= -4 || sci.decpt > nd + 15 {
        push_sci(out, neg, &sci.digits, b'e', sci.decpt - 1, true);
    } else {
        push_plain(out, neg, &sci.digits, sci.decpt);
    }
}

/// `digits` with its decimal point `decpt` places from the left, which may need leading zeros,
/// trailing zeros, or both.
pub(crate) fn push_plain(out: &mut Bytes, neg: bool, digits: &str, decpt: i64) {
    if neg {
        rt::push_byte(out, b'-');
    }
    let n: i64 = digits.len() as u64 as i64;
    if decpt <= 0 {
        rt::push_bytes(out, "0.".as_bytes());
        for _ in 0..-decpt {
            rt::push_byte(out, b'0');
        }
        rt::push_bytes(out, digits.as_bytes());
    } else if decpt >= n {
        rt::push_bytes(out, digits.as_bytes());
        for _ in 0..decpt - n {
            rt::push_byte(out, b'0');
        }
    } else {
        rt::push_bytes(out, (&digits[..decpt as u64 as usize]).as_bytes());
        rt::push_byte(out, b'.');
        rt::push_bytes(
            out,
            (&digits[decpt as u64 as usize..digits.len()]).as_bytes(),
        );
    }
}

/// `e+16`, `e-05`: jq always writes the sign, and a double's exponent keeps two digits.
pub(crate) fn push_signed_exponent(out: &mut Bytes, e: i64, pad: bool) {
    rt::push_byte(out, if e < 0 { b'-' } else { b'+' });
    let v: u64 = if e < 0 { (-e) as u64 } else { e as u64 };
    if pad && v < 10 {
        rt::push_byte(out, b'0');
    }
    rt::bytes::bytes_::push_u64(out, v);
}

/// The text a computed number keeps: push_double's bytes behind a leading plus, which no JSON
/// literal can start with, so push_number_text writes the rest as it is and never re-lays a
/// computed number out as a literal.
pub(crate) fn double_text(x: f64) -> Str {
    let mut b: Bytes = Bytes::with_capacity(32);
    rt::push_byte(&mut b, b'+');
    push_double(&mut b, x);
    bytes_to_str(&b).unwrap_or_else(|_| Str::lit("0"))
}

/// `v` as compact JSON text: what `tostring` answers for a non-string and what `tojson` answers.
pub(crate) fn to_json_text(v: &Value) -> Str {
    match v {
        Value::Null => return Str::lit("null"),
        Value::Bool(value) => {
            return if *value {
                Str::lit("true")
            } else {
                Str::lit("false")
            };
        }
        Value::Number(nv) => {
            let t = &nv.text;
            match classify_direct_number(t.as_bytes()) {
                DirectNum::Lit(s) => return s,
                DirectNum::Slice(off) => return Str::from(&t[off as usize..t.len()]),
                DirectNum::Reformat => {}
            }
        }
        _ => {}
    }
    let mut out: Bytes = Bytes::with_capacity(64);
    render(
        v,
        Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        },
        0,
        &mut out,
    );
    if out.len() <= 23 {
        bytes_to_str(&out).unwrap_or_default()
    } else {
        rt::bytes_into_str(out).unwrap_or_default()
    }
}
