//! `apps/bjq/jq_stdlib/math_time.blood`.
use crate::*;

// ---------------------------------------------------------------- float / math
/// C `cbrt` as glibc computes it (the fdlibm polynomial plus `frexp`/`ldexp` remapping), so
/// `jq`'s own bytes come out rather than a correctly rounded but different last digit.
pub(crate) fn libm_cbrt(x: f64) -> f64 {
    if x.is_nan() || x == 1.0 / 0.0 || x == -1.0 / 0.0 || x == 0.0 {
        return x + x;
    }
    let (xm, exp) = elem_frexp(x.abs());
    let xe = exp as i64;
    let p0: f64 = 0.784932344976639262 - 0.145263899385486377 * xm;
    let p1: f64 = -1.83469277483613086 + p0 * xm;
    let p2: f64 = 2.44693122563534430 + p1 * xm;
    let p3: f64 = -2.11499494167371287 + p2 * xm;
    let p4: f64 = 1.50819193781584896 + p3 * xm;
    let u: f64 = 0.354895765043919860 + p4 * xm;
    let t2: f64 = u * u * u;
    let rem: i64 = xe - (xe / 3) * 3;
    let fi: u64 = (2 + rem) as u64;
    let f: f64 = if fi == 0 {
        1.0 / 1.5874010519681994748
    } else if fi == 1 {
        1.0 / 1.2599210498948731648
    } else if fi == 2 {
        1.0
    } else if fi == 3 {
        1.2599210498948731648
    } else {
        1.5874010519681994748
    };
    let ym: f64 = u * (t2 + 2.0 * xm) / (2.0 * t2 + xm) * f;
    elem_ldexp(if x > 0.0 { ym } else { 0.0 - ym }, xe / 3)
}

/// One unary float builtin's value, or the exact `number required` fault jq gives.
pub(crate) fn math_unary_into(
    op: Builtin,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match input {
        Value::Number(value) => {
            let x: f64 = text_f64(&value.text);
            let answer: f64 = match op {
                Builtin::Fabs => x.abs(),
                Builtin::Trunc => x.trunc(),
                Builtin::Sqrt => x.sqrt(),
                Builtin::Cbrt => libm_cbrt(x),
                Builtin::Log => rt::math::ln(x),
                Builtin::Log2 => rt::math::log2(x),
                Builtin::Log10 => rt::math::log10(x),
                Builtin::Exp => sp_exp(x, 0.0),
                Builtin::Exp2 => rt::math::exp2(x),
                Builtin::Sin => rt::math::sin(x),
                Builtin::Cos => rt::math::cos(x),
                Builtin::Tan => rt::math::tan(x),
                Builtin::Asin => rt::math::asin(x),
                Builtin::Acos => rt::math::acos(x),
                Builtin::Atan => rt::math::atan(x),
                _ => x,
            };
            out.push_grown(number_of(answer));
            Ok(())
        }
        other => Err(runtime(&rt::text(&[&describe(other), &" number required"]))),
    }
}

/// C `fmod`, exactly: binary long division on the significands, the same reduction the
/// compiler's wasm runtime emits. The naive `x - trunc(x / y) * y` overflows for `1e308` and
/// loses the low bits for `1e20`, while this answers `fmod(1e20; 3) == 1` and
/// `fmod(1e308; 1e-10) == 8.242447678659312e-11`.
pub(crate) fn f64_fmod(x: f64, y: f64) -> f64 {
    let ux: u64 = x.to_bits();
    let uy: u64 = y.to_bits();
    let ex0: i64 = ((ux >> 52u64) & 0x7ff) as i64;
    let ey0: i64 = ((uy >> 52u64) & 0x7ff) as i64;
    let sx: u64 = ux >> 63u64;
    let xabs: u64 = ux << 1u64;
    let yabs: u64 = uy << 1u64;
    // y zero or NaN, or x infinite or NaN: NaN (which jq prints as null).
    if yabs == 0 || yabs > 0xffe0000000000000 || ex0 == 0x7ff {
        return f64::NAN;
    }
    if xabs <= yabs {
        if xabs == yabs {
            return 0.0 * x;
        }
        return x;
    }
    let mant_mask: u64 = 4503599627370495;
    let implicit: u64 = 4503599627370496;
    let mut uxn: u64 = 0;
    let mut ex: i64 = 0;
    if ex0 == 0 {
        let mant: u64 = ux & mant_mask;
        let c: u64 = mant.leading_zeros() as u64;
        uxn = mant << (c - 11);
        ex = 12 - c as i64;
    } else {
        uxn = (ux & mant_mask) | implicit;
        ex = ex0;
    }
    let mut uyn: u64 = 0;
    let mut ey: i64 = 0;
    if ey0 == 0 {
        let mant: u64 = uy & mant_mask;
        let c: u64 = mant.leading_zeros() as u64;
        uyn = mant << (c - 11);
        ey = 12 - c as i64;
    } else {
        uyn = (uy & mant_mask) | implicit;
        ey = ey0;
    }
    let mut uxi: u64 = uxn;
    let mut exi: i64 = ex;
    while exi > ey {
        // Blood's `-` is checked; the reduction needs the wrap the C algorithm relies on.
        let sub: u64 = uxi.wrapping_sub(uyn);
        if sub == 0 {
            return 0.0 * x;
        }
        if (sub >> 63u64) == 0 {
            uxi = sub;
        }
        uxi = uxi << 1u64;
        exi = exi - 1;
    }
    let last: u64 = uxi.wrapping_sub(uyn);
    if last == 0 {
        return 0.0 * x;
    }
    let mut ur: u64 = if (last >> 63u64) == 0 { last } else { uxi };
    let mut er: i64 = exi;
    while (ur >> 52u64) == 0 {
        ur = ur << 1u64;
        er = er - 1;
    }
    let rbits: u64 = if er > 0 {
        (ur - implicit) | ((er as u64) << 52u64)
    } else {
        let sn: i64 = 1 - er;
        if sn >= 64 { 0 } else { ur >> sn as u64 }
    };
    f64::from_bits(rbits | (sx << 63u64))
}

pub(crate) fn math_value(op: Builtin, left: &Value, right: &Value) -> Result<Value, Fault> {
    ensure_number(left)?;
    ensure_number(right)?;
    let x = as_f64(left);
    let y = as_f64(right);
    let answer: f64 = match op {
        Builtin::Pow => rt::math::pow(x, y),
        Builtin::Atan2 => rt::math::atan2(x, y),
        Builtin::Hypot => rt::math::hypot(x, y),
        Builtin::Fmax => rt::f64_max(x, y),
        Builtin::Fmin => rt::f64_min(x, y),
        Builtin::Fmod => f64_fmod(x, y),
        Builtin::Jn => sp_jn(x, y),
        Builtin::Yn => sp_yn(x, y),
        _ => extra_binary(op, x, y)?,
    };
    Ok(number_of(answer))
}

/// `pow(a; b)`, `atan2(a; b)`, `hypot(a; b)`, `fmax(a; b)`, `fmin(a; b)` and `fmod(a; b)`:
/// both arguments are filters and every pair they make is computed. jq evaluates the right side
/// first, so the loop runs rights outer / lefts inner and an empty right side makes no value —
/// `pow("bad"; empty)` is `empty`, not a type error.
pub(crate) fn math_binary_into(
    ast: &mut Ast,
    op: Builtin,
    a: NodeId,
    b: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut rights: Vec<Value> = Vec::new();
    eval_into(ast, b, input, &mut rights)?;
    for j in 0..rights.len() as u64 {
        let mut lefts = Vec::new();
        eval_into(ast, a, input, &mut lefts)?;
        for i in 0..lefts.len() as u64 {
            out.push_grown(math_value(op, &lefts[i as usize], &rights[j as usize])?);
        }
    }
    Ok(())
}

pub(crate) fn ensure_number(v: &Value) -> Result<(), Fault> {
    match v {
        Value::Number(..) => Ok(()),
        other => Err(runtime(&rt::text(&[
            &type_name(other),
            &" (",
            &to_json_text(other),
            &") number required",
        ]))),
    }
}

// ---------------------------------------------------------------- diagnostics
/// The text `stderr` writes for a value: a string raw, anything else its compact JSON. Null is
/// the four bytes `null`, and nothing here adds a newline — jq's `stderr` writes the value and
/// stops there.
pub(crate) fn stderr_text_of(v: &Value) -> Str {
    match v {
        Value::Str(value) => rt::owned(&value),
        other => to_json_text(other),
    }
}

/// The text `halt_error` writes for its input: a string raw with no newline, nothing at all for
/// null, and any other value's compact JSON followed by a newline (jq's `fprintf("%s\n")`).
pub(crate) fn halt_error_text_of(v: &Value) -> Str {
    match v {
        Value::Str(value) => rt::owned(&value),
        Value::Null => Str::new(),
        other => rt::str_concat(&to_json_text(other), "\n"),
    }
}

/// Send diagnostics as they are made, including from an unbounded generator.
pub(crate) fn queue_diag(ast: &mut Ast, s: &str) {
    query_host::diagnostic(&mut ast.diag, s);
}

/// `debug` and `debug(msg)`: the value (or every `msg` output) written to stderr as
/// `["DEBUG:",value]`, while the input passes through unchanged.
pub(crate) fn emit_debug(ast: &mut Ast, arg: Option<NodeId>, input: &Value) -> Result<(), Fault> {
    match arg {
        None => {
            debug_line(ast, input);
            Ok(())
        }
        Some(a) => {
            let conts: Vec<Cont> = vec![Cont {
                id: a,
                env: ast.cur,
                kind: ContKind::Debug,
            }];
            let mut sink = sink_buf(Vec::new());
            let failed: Option<Fault> = {
                let _layer_6 = DiscardStdio::provide();

                match 'try_5: {
                    match eval_stage_limited(ast, a, &conts, 0, input, None, &mut sink) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(err) => Some(err),
                }
            };
            if let Some(err) = &failed {
                return Err(err.clone());
            };
            Ok(())
        }
    }
}

pub(crate) fn debug_into(
    ast: &mut Ast,
    arg: Option<NodeId>,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    emit_debug(ast, arg, input)?;
    out.push_grown(clone_value(input));
    Ok(())
}

pub(crate) fn debug_line(ast: &mut Ast, v: &Value) {
    let line: Str = rt::str_concat(&rt::str_concat("[\"DEBUG:\",", &to_json_text(v)), "]\n");
    queue_diag(ast, &line);
}

/// `stderr`: the value written raw (no newline) to stderr, and the same value passes on.
pub(crate) fn emit_stderr(ast: &mut Ast, input: &Value) {
    let text: Str = stderr_text_of(input);
    if !text.is_empty() {
        queue_diag(ast, &text);
    }
}

pub(crate) fn stderr_into(ast: &mut Ast, input: &Value, out: &mut Vec<Value>) {
    emit_stderr(ast, input);
    out.push_grown(clone_value(input));
}

/// `halt_error`'s exit code text. jq returns the number as an `int` and exits
/// `code > 0 ? code : 0`, so a negative, NaN or past-`INT_MAX` code is 0 (jq 1.7.1 exits 0 for
/// `halt_error(-1)`, `halt_error(nan)` and `halt_error(1e18)`), a fraction truncates, and the
/// status byte keeps the low eight bits (`256` is 0).
pub(crate) fn halt_code_text(input: &Value, v: &Value) -> Result<Str, Fault> {
    match v {
        Value::Number(value) => {
            let x: f64 = text_f64(&value.text);
            if x.is_nan() || x <= -2147483648.0 || x >= 2147483648.0 {
                return Ok(Str::lit("0"));
            }
            let n: i64 = x as i64;
            Ok(i64_text(n % 256))
        }
        _ => Err(runtime(&rt::text(&[
            &describe(input),
            &" halt_error/1: number required",
        ]))),
    }
}

// ---------------------------------------------------------------- UTC time
/// The broken-down UTC fields of a whole-second timestamp. `y` is the full year (jq's arrays
/// carry full years), `mo` is 0-based like `struct tm`, and `wday`/`yday` always describe the
/// date itself, so a normalized array can never read past `WEEKDAYS_LONG` or `MONTHS_LONG`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CivilTime {
    pub(crate) y: i64,
    pub(crate) mo: i64,
    pub(crate) d: i64,
    pub(crate) hh: i64,
    pub(crate) mm: i64,
    pub(crate) ss: i64,
    pub(crate) wday: i64,
    pub(crate) yday: i64,
}

/// The far edge of a whole-second datetime, 2^56 seconds (some 2.28 billion years): inside it
/// `days * 86400` cannot overflow an `i64`, and the 32-bit `tm_year` check below narrows the
/// real bound. Anything past it has no C `gmtime` representation at all.
pub(crate) const CIVIL_SECS_LIMIT: i64 = 72057594037927936;

/// C's `struct tm` stores `tm_year` as an `int` counting from 1900, so this is the widest year
/// any C date routine accepts.
pub(crate) fn year_in_range(y: i64) -> bool {
    let tm_year: i64 = y - 1900;
    tm_year >= -2147483648 && tm_year <= 2147483647
}

/// The 32-bit `struct tm` field `x` truncates to, or `None` when it does not fit one.
pub(crate) fn field_in_i32(x: f64) -> Option<i64> {
    match f64_to_i64_checked(x) {
        Some(n) => {
            if n >= -2147483648 && n <= 2147483647 {
                Some(n)
            } else {
                None
            }
        }
        None => None,
    }
}

/// The proleptic-Gregorian day number a broken-down date names, with month and day overflow
/// normalized the way `timegm` normalizes them: month 13 is the next January and day 32 the
/// first of the next month.
pub(crate) fn days_of_civil(y: i64, mo: i64, d: i64) -> i64 {
    let total: i64 = y * 12 + mo;
    let y2: i64 = rt::i64_::div_floor(total, 12);
    let m2: i64 = total - y2 * 12;
    days_from_civil(y2, m2 + 1, 1) + (d - 1)
}

/// The UTC civil time `secs` names. A second count with no 32-bit `tm_year` representation is
/// jq's `error converting number of seconds since epoch to datetime`, never a wrapping day,
/// month or hour.
pub(crate) fn checked_civil(secs: i64) -> Option<CivilTime> {
    if secs < -CIVIL_SECS_LIMIT || secs > CIVIL_SECS_LIMIT {
        return None;
    }
    let days: i64 = rt::i64_::div_floor(secs, 86400);
    let rem: i64 = secs - days * 86400;
    let mut y: i64 = 0;
    let mut mo: i64 = 0;
    let mut d: i64 = 0;
    civil_from_days(days, &mut y, &mut mo, &mut d);
    if !year_in_range(y) {
        return None;
    }
    let raw_w: i64 = (days + 4) % 7;
    let wday: i64 = if raw_w < 0 { raw_w + 7 } else { raw_w };
    let yday: i64 = days - days_from_civil(y, 1, 1);
    Some(CivilTime {
        y,
        mo: mo - 1,
        d,
        hh: rem / 3600,
        mm: rem % 3600 / 60,
        ss: rem % 60,
        wday,
        yday,
    })
}

pub(crate) fn civil_of_seconds(secs: i64) -> Result<CivilTime, Fault> {
    let Some(c) = checked_civil(secs) else {
        return Err(runtime(
            "error converting number of seconds since epoch to datetime",
        ));
    };
    Ok(c)
}

/// `gmtime`: the input's UTC fields as jq prints them, its seconds field carrying the fractional
/// part as `fsecs - floor(fsecs)` while the date itself comes from the truncated time.
pub(crate) fn gmtime_into(op: Builtin, input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::Number(value) => {
            let fsecs: f64 = text_f64(&value.text);
            let secs: i64 = match f64_to_i64_checked(fsecs) {
                Some(s) => s,
                None => {
                    return Err(runtime(
                        "error converting number of seconds since epoch to datetime",
                    ));
                }
            };
            let c = calendar_seconds(secs, matches!(op, Builtin::Localtime))?;
            let frac: f64 = fsecs - fsecs.floor();
            let mut items: Vec<Value> = Vec::new();
            items.push_grown(Value::Number(Number {
                text: i64_text(c.y),
            }));
            items.push_grown(Value::Number(Number {
                text: i64_text(c.mo),
            }));
            items.push_grown(Value::Number(Number {
                text: i64_text(c.d),
            }));
            items.push_grown(Value::Number(Number {
                text: i64_text(c.hh),
            }));
            items.push_grown(Value::Number(Number {
                text: i64_text(c.mm),
            }));
            items.push_grown(number_of(c.ss as f64 + frac));
            items.push_grown(Value::Number(Number {
                text: i64_text(c.wday),
            }));
            items.push_grown(Value::Number(Number {
                text: i64_text(c.yday),
            }));
            out.push_grown(list_of(items));
            Ok(())
        }
        _ => Err(runtime(&rt::text(&[
            &builtin_name(op),
            &"() requires numeric inputs",
        ]))),
    }
}

/// jq requires eight numeric fields. Formatting trusts even inconsistent
/// weekday/year-day values; only conversion to epoch seconds normalizes them.
/// Guard all float-to-integer conversions and all name table lookups.
pub(crate) fn civil_of_array(v: &Value) -> Result<Option<CivilTime>, Fault> {
    let Value::List(items) = v else {
        return Ok(None);
    };
    if items.len() < 8 {
        return Ok(None);
    }
    let mut nums: [i64; 8] = [0i64; 8];
    for i in 0..8u64 {
        let Value::Number(n) = &items[i as usize] else {
            return Ok(None);
        };
        let Some(field) = field_in_i32(text_f64(&n.text)) else {
            return Err(runtime(
                "error converting number of seconds since epoch to datetime",
            ));
        };
        nums[i as usize] = field;
    }
    if !year_in_range(nums[0]) {
        return Err(runtime(
            "error converting number of seconds since epoch to datetime",
        ));
    }
    Ok(Some(CivilTime {
        y: nums[0],
        mo: nums[1],
        d: nums[2],
        hh: nums[3],
        mm: nums[4],
        ss: nums[5],
        wday: nums[6],
        yday: nums[7],
    }))
}

pub(crate) fn civil_epoch(c: CivilTime) -> i64 {
    days_of_civil(c.y, c.mo, c.d) * 86400 + c.hh * 3600 + c.mm * 60 + c.ss
}

/// glibc timegm normalizes overflow, but -1 is also its failure sentinel.
pub(crate) fn mktime_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    if !matches!(input, Value::List(_)) {
        return Err(runtime("mktime requires array inputs"));
    }
    let Some(c) = civil_of_array(input)? else {
        return Err(runtime("mktime requires parsed datetime inputs"));
    };
    let secs = civil_epoch(c);
    if secs == -1 || matches!(checked_civil(secs), None) {
        return Err(runtime("invalid gmtime representation"));
    }
    out.push_grown(number_of(secs as f64));
    Ok(())
}

pub(crate) const WEEKDAYS_LONG: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

pub(crate) const WEEKDAYS_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

pub(crate) const MONTHS_LONG: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub(crate) const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `%y`/`%D`'s year within the century: jq's glibc prints 99 for year -1 and 00 for year
/// -100, so the modulo is taken into 0..99 rather than left signed.
pub(crate) fn two_digit_year(y: i64) -> i64 {
    let r: i64 = y % 100;
    if r < 0 { r + 100 } else { r }
}

/// A weekday name, or jq's `?` for an index no table holds. glibc prints `?` for an invalid
/// `tm_wday`/`tm_mon`, and normalization keeps these in range; the guard is what keeps a future
/// bug from reading past the table.
pub(crate) fn weekday_long(w: i64) -> Str {
    if w >= 0 && w < 7 {
        Str::from(WEEKDAYS_LONG[w as u64 as usize])
    } else {
        Str::lit("?")
    }
}

pub(crate) fn weekday_short(w: i64) -> Str {
    if w >= 0 && w < 7 {
        Str::from(WEEKDAYS_SHORT[w as u64 as usize])
    } else {
        Str::lit("?")
    }
}

pub(crate) fn month_long(m: i64) -> Str {
    if m >= 0 && m < 12 {
        Str::from(MONTHS_LONG[m as u64 as usize])
    } else {
        Str::lit("?")
    }
}

pub(crate) fn month_short(m: i64) -> Str {
    if m >= 0 && m < 12 {
        Str::from(MONTHS_SHORT[m as u64 as usize])
    } else {
        Str::lit("?")
    }
}

/// A dash suppresses the directive's natural padding. An explicit width still
/// applies to the result, with spaces just as for a text field.
pub(crate) fn push_time_number(out: &mut Str, flags: TimeFlags, value: i64, digits: u64) {
    assert!(digits >= 1);
    let width = if matches!(flags.pad, TimePad::Unpadded) {
        flags.width
    } else {
        flags.width.max(digits)
    };
    if matches!(flags.pad, TimePad::Space | TimePad::Unpadded) {
        rt::text::push_pad_start(out, &i64_text(value), width, rt::text::Char(b' ' as u32));
    } else {
        if value < 0 {
            rt::text::push_byte(out, b'-');
        }
        let places = if value < 0 { width - 1 } else { width };
        rt::text::push_u64_pad_start(
            out,
            rt::i64_::unsigned_abs(value),
            places,
            rt::text::Char(b'0' as u32),
        );
    }
}

pub(crate) fn time_fill(flags: TimeFlags) -> u32 {
    if matches!(flags.pad, TimePad::Zero) {
        rt::text::Char(b'0' as u32)
    } else {
        rt::text::Char(b' ' as u32)
    }
}

pub(crate) fn push_time_text(out: &mut Str, flags: TimeFlags, code: u8, text: &str) {
    // glibc measures zone names in bytes; push_pad_start counts scalars.
    let width = if code == b'Z' && flags.width > 0 {
        flags
            .width
            .saturating_sub(text.len() as u64 - rt::text::char_count(text))
    } else {
        flags.width
    };
    let fill = time_fill(flags);
    if code == b'P' || (flags.change_case && matches!(code, b'p' | b'Z')) {
        rt::text::push_pad_start(out, &rt::text::ascii_lower_str(text), width, fill);
    } else if flags.upper || (flags.change_case && matches!(code, b'A' | b'a' | b'B' | b'b' | b'h'))
    {
        rt::text::push_pad_start(out, &rt::text::ascii_upper_str(text), width, fill);
    } else {
        rt::text::push_pad_start(out, text, width, fill);
    }
}

pub(crate) fn push_time_field(
    out: &mut Str,
    c: CivilTime,
    code: u8,
    flags: TimeFlags,
    literal: &str,
) {
    let (value, digits): (i64, u64) = match code {
        b'Y' => (c.y, 1),
        b'C' => (rt::i64_::div_floor(c.y, 100), 1),
        b'y' => (two_digit_year(c.y), 2),
        b'm' => (c.mo + 1, 2),
        b'd' | b'e' => (c.d, 2),
        b'H' | b'k' => (c.hh, 2),
        b'I' | b'l' => {
            let h = c.hh % 12;
            (if h == 0 { 12 } else { h }, 2)
        }
        b'M' => (c.mm, 2),
        b'S' => (c.ss, 2),
        b'j' => (c.yday + 1, 3),
        b'u' => (if c.wday == 0 { 7 } else { c.wday }, 1),
        b'w' => (c.wday, 1),
        b'U' => ((c.yday + 7 - c.wday) / 7, 2),
        b'W' => ((c.yday + 7 - (c.wday + 6) % 7) / 7, 2),
        b'g' | b'G' | b'V' => {
            // The week containing Thursday determines the ISO week year.
            let thursday = days_from_civil(c.y, 1, 1) + c.yday + 3 - (c.wday + 6) % 7;
            let mut y = c.y;
            let mut m: i64 = 0;
            let mut d: i64 = 0;
            civil_from_days(thursday, &mut y, &mut m, &mut d);
            if code == b'G' {
                (y, 1)
            } else if code == b'g' {
                (two_digit_year(y), 2)
            } else {
                ((thursday - days_from_civil(y, 1, 1)) / 7 + 1, 2)
            }
        }
        b'z' => {
            // glibc applies the width to the sign and the offset separately.
            rt::text::push_pad_start(out, "+", flags.width, time_fill(flags));
            (0, 4)
        }
        _ => {
            let text_own__;
            let text: &str = match code {
                b'A' => {
                    text_own__ = weekday_long(c.wday);
                    &*text_own__
                }
                b'a' => {
                    text_own__ = weekday_short(c.wday);
                    &*text_own__
                }
                b'B' => {
                    text_own__ = month_long(c.mo);
                    &*text_own__
                }
                b'b' | b'h' => {
                    text_own__ = month_short(c.mo);
                    &*text_own__
                }
                b'p' | b'P' => {
                    if c.hh < 12 {
                        "AM"
                    } else {
                        "PM"
                    }
                }
                // glibc pads epoch seconds as text, including the sign.
                b's' => {
                    text_own__ = i64_text(civil_epoch(c) - standard_offset(c));
                    &*text_own__
                }
                b'Z' => {
                    text_own__ = query_host::zone_name(standard_offset(c));
                    &*text_own__
                }
                b'F' => {
                    text_own__ = format_civil(c, "%Y-%m-%d");
                    &*text_own__
                }
                b'T' | b'X' => {
                    text_own__ = format_civil(c, "%H:%M:%S");
                    &*text_own__
                }
                b'R' => {
                    text_own__ = format_civil(c, "%H:%M");
                    &*text_own__
                }
                b'D' | b'x' => {
                    text_own__ = format_civil(c, "%m/%d/%y");
                    &*text_own__
                }
                b'c' => {
                    text_own__ = format_civil(c, "%a %b %e %T %Y");
                    &*text_own__
                }
                b'r' => {
                    text_own__ = format_civil(c, "%I:%M:%S %p");
                    &*text_own__
                }
                b'n' => "\n",
                b't' => "\t",
                b'%' => "%",
                _ => {
                    text_own__ = rt::owned(&literal);
                    &*text_own__
                }
            };
            push_time_text(out, flags, code, text);
            return;
        }
    };
    push_time_number(out, flags, value, digits);
}

/// In the C locale glibc ignores either modifier on some directives, including %Z.
pub(crate) fn accepts_time_modifier(modifier: u8, code: u8) -> bool {
    match code {
        b'%' | b'n' | b't' | b'p' | b'P' | b'r' | b'R' | b'T' | b's' | b'u' | b'z' | b'Z'
        | b'C' | b'y' => true,
        b'c' | b'x' | b'X' | b'Y' => modifier == b'E',
        b'b' | b'B' | b'h' | b'd' | b'e' | b'g' | b'G' | b'H' | b'I' | b'j' | b'k' | b'l'
        | b'm' | b'M' | b'S' | b'U' | b'V' | b'w' | b'W' => modifier == b'O',
        _ => false,
    }
}

/// jq gives strftime the format length plus 100 bytes, including the final NUL.
pub(crate) fn format_civil(c: CivilTime, fmt: &str) -> Str {
    let limit = fmt.len() as u64 + 99;
    let mut out = Str::new();
    let mut at: u64 = 0;
    while at < fmt.len() as u64 {
        let start = rt::bytes::find_byte(fmt.as_bytes(), at, fmt.len() as u64, b'%');
        out.push_str(&fmt[at as usize..start as usize]);
        if start == fmt.len() as u64 {
            break;
        }
        at = start + 1;
        let mut flags = time_flags(fmt, &mut at);
        if out.len() as u64 > limit || flags.width > limit - out.len() as u64 {
            return Str::new();
        }
        if at == fmt.len() as u64 {
            rt::text::push_pad_start(
                &mut out,
                &fmt[start as usize..at as usize],
                flags.width,
                time_fill(flags),
            );
            break;
        }
        let mut code = fmt.as_bytes()[at as usize];
        at += rt::text::scalar_len(code);
        if matches!(code, b'E' | b'O') && at < fmt.len() as u64 {
            let sub = fmt.as_bytes()[at as usize];
            at += rt::text::scalar_len(sub);
            if accepts_time_modifier(code, sub) {
                code = sub;
            } else if flags.change_case && matches!(sub, b'b' | b'h') {
                // glibc applies # to abbreviated months before rejecting E.
                flags.upper = true;
            }
        }
        if matches!(flags.pad, TimePad::Default) && matches!(code, b'e' | b'k' | b'l') {
            flags.pad = TimePad::Space;
        }
        push_time_field(&mut out, c, code, flags, &fmt[start as usize..at as usize]);
    }
    if out.len() as u64 > limit {
        Str::new()
    } else {
        out
    }
}

/// A format argument is a generator. Each format is consumed before the
/// generator resumes, so a later failure cannot erase an earlier answer.
pub(crate) fn time_apply(op: Builtin, input: &Value, format: &Value) -> Result<Value, Fault> {
    if matches!(op, Builtin::Strptime) {
        return parse_time(input, format);
    }
    let name = builtin_name(op);
    let Value::Str(fmt) = format else {
        return Err(runtime(&rt::text(&[&name, &"/1 requires a string format"])));
    };
    let c: CivilTime = match input {
        Value::Number(n) => {
            let Some(seconds) = f64_to_i64_checked(text_f64(&n.text)) else {
                return Err(runtime(
                    "error converting number of seconds since epoch to datetime",
                ));
            };
            calendar_seconds(seconds, matches!(op, Builtin::Strflocaltime))?
        }
        _ => {
            let Some(parsed) = civil_of_array(input)? else {
                return Err(runtime(&rt::text(&[
                    &name,
                    &"/1 requires parsed datetime inputs",
                ])));
            };
            parsed
        }
    };
    let end = rt::bytes::find_byte(fmt.as_bytes(), 0, fmt.len() as u64, 0);
    let text = format_civil(c, &fmt[..end as usize]);
    if text.is_empty() {
        return Err(runtime(&rt::text(&[&name, &"/1: unknown system failure"])));
    }
    Ok(Value::Str(text))
}

/// `now`: the wall clock the entry point read once, as seconds since the epoch.
pub(crate) fn now_into(out: &mut Vec<Value>) {
    out.push_grown(number_of(query_host::now_ns() as f64 / 1000000000.0));
}

/// `isnan`, `isinfinite`, `isfinite` and `isnormal` as jq answers them: false for anything that
/// is not a number (only `fabs` and the arithmetic float builtins fault on a non-number).
pub(crate) fn predicate_into(which: Builtin, input: &Value, out: &mut Vec<Value>) {
    let answer: bool = match input {
        Value::Number(value) => {
            let x: f64 = text_f64(&value.text);
            if matches!(which, Builtin::Isnan) {
                x.is_nan()
            } else if matches!(which, Builtin::Isinfinite) {
                x.is_infinite()
            } else if matches!(which, Builtin::Isfinite) {
                !x.is_infinite()
            } else {
                f64_is_normal(x)
            }
        }
        _ => false,
    };
    out.push_grown(Value::Bool(answer));
}
