//! `printf` format compilation and rendering.

use std::rc::Rc;

use crate::lru::Lru;
use crate::num::{self, fmt_u64};
use crate::utf;

#[cfg(test)]
#[path = "tests/fmt.rs"]
pub mod ported;

pub const MAX_STR: usize = 1 << 30;
const MAX_DIM: u64 = 1_000_000;

/// Estimated size of a compiled part.
const PART_COST: usize = 24;

const LEFT: u8 = 1;
const PLUS: u8 = 2;
const SPACE: u8 = 4;
const ALT: u8 = 8;
const ZERO: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Dim {
    None,
    Lit(usize),
    Star,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spec {
    conv: u8,
    flags: u8,
    width: Dim,
    prec: Dim,
}

#[derive(Debug, PartialEq)]
enum Part {
    Lit(Vec<u8>),
    Spec(Spec),
}

#[derive(Debug, PartialEq)]
pub struct Plan {
    parts: Vec<Part>,
    /// Conversion letter consuming each argument; `*` for a dynamic width or precision.
    pub args: Vec<u8>,
}

#[derive(Clone, Copy)]
pub enum Arg<'a> {
    Num(f64),
    Str(&'a [u8]),
}

type Res<T> = Result<T, &'static str>;

const TOO_WIDE: &str = "printf width or precision exceeds 1000000";
pub const TOO_LONG: &str = "string length limit exceeded";

fn is_conv(c: u8) -> bool {
    b"sdiuoxXfFeEgGaAc".contains(&c)
}

pub fn compile(raw: &[u8]) -> Res<Plan> {
    let at = |i: usize| raw.get(i).copied().unwrap_or(0);
    let digits = |i: &mut usize| -> Res<usize> {
        let mut v = 0u64;
        while at(*i).is_ascii_digit() {
            v = v * 10 + u64::from(at(*i) - b'0');
            if v > MAX_DIM {
                return Err(TOO_WIDE);
            }
            *i += 1;
        }
        Ok(v as usize)
    };
    let no_dollar = |i: usize| match at(i) {
        b'$' => Err("'$' not permitted in awk formats"),
        _ => Ok(()),
    };
    let mut plan = Plan {
        parts: vec![],
        args: vec![],
    };
    let mut i = 0;
    while i < raw.len() {
        let pct = memchr::memchr(b'%', &raw[i..]).map_or(raw.len(), |p| p + i);
        if pct > i {
            plan.parts.push(Part::Lit(raw[i..pct].to_vec()));
        }
        if pct == raw.len() {
            break;
        }
        i = pct + 1;
        let mut spec = Spec {
            conv: b'%',
            flags: 0,
            width: Dim::None,
            prec: Dim::None,
        };
        loop {
            spec.flags |= match at(i) {
                b'-' => LEFT,
                b'+' => PLUS,
                b' ' => SPACE,
                b'#' => ALT,
                b'0' => ZERO,
                b'\'' => 0,
                _ => break,
            };
            i += 1;
        }
        if at(i) == b'*' {
            i += 1;
            no_dollar(i)?;
            plan.args.push(b'*');
            spec.width = Dim::Star;
        } else if at(i).is_ascii_digit() {
            spec.width = Dim::Lit(digits(&mut i)?);
            no_dollar(i)?;
        }
        if at(i) == b'.' {
            i += 1;
            if at(i) == b'*' {
                i += 1;
                no_dollar(i)?;
                plan.args.push(b'*');
                spec.prec = Dim::Star;
            } else if at(i) == b'-' {
                // A negative precision counts as none.
                i += 1;
                while at(i).is_ascii_digit() {
                    i += 1;
                }
                no_dollar(i)?;
            } else {
                spec.prec = Dim::Lit(digits(&mut i)?);
                no_dollar(i)?;
            }
        }
        let modifier = at(i);
        let had_modifier = b"hljztL".contains(&modifier) && i < raw.len();
        if had_modifier {
            i += 1;
            if (modifier == b'h' || modifier == b'l') && at(i) == modifier {
                i += 1;
            }
        }
        if i >= raw.len() {
            return Err(if had_modifier {
                "weird printf conversion"
            } else {
                "incomplete printf format specifier"
            });
        }
        let c = raw[i];
        i += 1;
        if c != b'%' {
            if !is_conv(c) {
                return Err("weird printf conversion");
            }
            plan.args.push(c);
            spec.conv = c;
        }
        plan.parts.push(Part::Spec(spec));
    }
    Ok(plan)
}

/// Formats computed at run time, compiled once each.
pub struct Cache(Lru<Vec<u8>, Plan>);

impl Cache {
    pub fn new() -> Cache {
        Cache(Lru::new(0))
    }

    /// A format is compiled before anything is dropped for it, so a bad one costs nothing.
    pub fn get(&mut self, raw: &[u8]) -> Res<Rc<Plan>> {
        if let Some(p) = self.0.get(raw) {
            return Ok(p);
        }
        let plan = compile(raw)?;
        let cost = raw.len() + plan.parts.len() * PART_COST;
        let kept = self.0.insert(raw.to_vec(), plan, cost);
        kept.ok_or("printf format cache budget exceeded")
    }
}

/// Number formatting state shared with `CONVFMT` conversion.
#[derive(Clone, Copy)]
pub struct Env<'a> {
    pub convfmt: &'a [u8],
    pub utf8: bool,
}

fn fill(out: &mut Vec<u8>, b: u8, n: usize) {
    out.resize(out.len() + n, b);
}

/// Emits `prefix`, zero or blank padding, and `body`.
fn pad(
    out: &mut Vec<u8>,
    prefix: &[u8],
    zeros: usize,
    body: &[u8],
    flags: u8,
    width: usize,
    zero_ok: bool,
) {
    let gap = width.saturating_sub(prefix.len() + zeros + body.len());
    let left = flags & LEFT != 0;
    let zero = zero_ok && !left && flags & ZERO != 0;
    if !left && !zero {
        fill(out, b' ', gap);
    }
    out.extend_from_slice(prefix);
    fill(out, b'0', zeros + if zero { gap } else { 0 });
    out.extend_from_slice(body);
    if left {
        fill(out, b' ', gap);
    }
}

fn pad_text(out: &mut Vec<u8>, s: &[u8], chars: usize, flags: u8, width: usize) {
    let gap = width.saturating_sub(chars);
    if flags & LEFT == 0 {
        fill(out, b' ', gap);
    }
    out.extend_from_slice(s);
    if flags & LEFT != 0 {
        fill(out, b' ', gap);
    }
}

fn sign(neg: bool, flags: u8) -> &'static [u8] {
    if neg {
        b"-"
    } else if flags & PLUS != 0 {
        b"+"
    } else if flags & SPACE != 0 {
        b" "
    } else {
        b""
    }
}

fn emit_text(
    out: &mut Vec<u8>,
    s: &[u8],
    flags: u8,
    width: usize,
    prec: Option<usize>,
    utf8: bool,
) {
    if width == 0 && prec.is_none() {
        out.extend_from_slice(s);
        return;
    }
    let s = match prec {
        Some(p) => &s[..utf::char_offset(s, p, utf8)],
        None => s,
    };
    pad_text(out, s, utf::char_len(s, utf8), flags, width);
}

fn emit_dec(
    out: &mut Vec<u8>,
    neg: bool,
    mag: u64,
    sign: &[u8],
    flags: u8,
    width: usize,
    prec: Option<usize>,
) {
    debug_assert!(!neg || sign == b"-");
    let mut buf = [0; 24];
    let d: &[u8] = if prec == Some(0) && mag == 0 {
        b""
    } else {
        fmt_u64(mag, &mut buf)
    };
    let zeros = prec.unwrap_or(0).saturating_sub(d.len());
    pad(out, sign, zeros, d, flags, width, prec.is_none());
}

fn char_of(x: f64) -> Option<char> {
    u32::try_from(num::to_i64_wrap(x))
        .ok()
        .and_then(char::from_u32)
}

fn emit_num(out: &mut Vec<u8>, x: f64, spec: Spec, width: usize, prec: Option<usize>, utf8: bool) {
    let flags = spec.flags;
    match spec.conv {
        b'd' | b'i' if x.is_finite() => {
            let t = x.trunc();
            if (-9_223_372_036_854_775_808.0..18_446_744_073_709_551_616.0).contains(&t) {
                let neg = t < 0.0;
                let mag = t.abs() as u64;
                emit_dec(out, neg, mag, sign(neg, flags), flags, width, prec);
            } else {
                let d = format!("{:.0}", t.abs());
                let zeros = prec.unwrap_or(0).saturating_sub(d.len());
                pad(
                    out,
                    sign(t < 0.0, flags),
                    zeros,
                    d.as_bytes(),
                    flags,
                    width,
                    prec.is_none(),
                );
            }
        }
        b'u' => emit_dec(out, false, num::to_u64_wrap(x), b"", flags, width, prec),
        b'o' | b'x' | b'X' => {
            let v = num::to_u64_wrap(x);
            let d = match spec.conv {
                _ if prec == Some(0) && v == 0 => String::new(),
                b'o' => format!("{v:o}"),
                b'x' => format!("{v:x}"),
                _ => format!("{v:X}"),
            };
            let mut zeros = prec.unwrap_or(0).saturating_sub(d.len());
            let mut prefix: &[u8] = b"";
            if flags & ALT != 0 {
                if spec.conv == b'o' {
                    if d.is_empty() || (v != 0 && zeros == 0) {
                        zeros += 1;
                    }
                } else if v != 0 {
                    prefix = if spec.conv == b'x' { b"0x" } else { b"0X" };
                }
            }
            pad(
                out,
                prefix,
                zeros,
                d.as_bytes(),
                flags,
                width,
                prec.is_none(),
            );
        }
        b'c' => {
            let mut buf = [num::to_i64_wrap(x) as u8, 0, 0, 0];
            let s = if utf8 {
                let c = char_of(x).unwrap_or(char::REPLACEMENT_CHARACTER);
                c.encode_utf8(&mut buf).as_bytes()
            } else {
                &buf[..1]
            };
            pad_text(out, s, 1, flags, width);
        }
        b's' => {
            let mut tmp = Vec::new();
            num::push_num(&mut tmp, x, b"%.6g", utf8);
            emit_text(out, &tmp, flags, width, prec, utf8);
        }
        conv => {
            let upper = conv.is_ascii_uppercase();
            let s = sign(x.is_sign_negative(), flags);
            if !x.is_finite() {
                let w: &[u8] = match (x.is_nan(), upper) {
                    (true, false) => b"nan",
                    (true, true) => b"NAN",
                    (false, false) => b"inf",
                    (false, true) => b"INF",
                };
                pad(out, s, 0, w, flags, width, false);
                return;
            }
            let alt = flags & ALT != 0;
            let mode = conv.to_ascii_lowercase();
            if width == 0 && mode != b'a' {
                out.extend_from_slice(s);
                num::push_float(out, x.abs(), mode, upper, prec.unwrap_or(6), alt);
                return;
            }
            let mut body = Vec::new();
            let mut prefix = s.to_vec();
            if mode == b'a' {
                prefix.extend_from_slice(if upper { b"0X" } else { b"0x" });
                num::push_hex_float(&mut body, x.abs(), upper, prec, alt);
            } else {
                num::push_float(&mut body, x.abs(), mode, upper, prec.unwrap_or(6), alt);
            }
            pad(out, &prefix, 0, &body, flags, width, true);
        }
    }
}

/// Resolves a `*` argument into `(negative, magnitude)`.
fn star(a: Arg, neg_ok: bool) -> Res<(bool, usize)> {
    let x = match a {
        Arg::Num(x) => x,
        Arg::Str(s) => num::to_num(s),
    };
    let t = if x.is_nan() { 0.0 } else { x.trunc() };
    if t < 0.0 && neg_ok {
        return Ok((true, 0));
    }
    if t.abs() > MAX_DIM as f64 {
        return Err(TOO_WIDE);
    }
    Ok((t < 0.0, t.abs() as usize))
}

pub fn render(out: &mut Vec<u8>, plan: &Plan, args: &[Arg], env: Env) -> Res<()> {
    if args.len() < plan.args.len() {
        return Err("not enough arguments to satisfy format string");
    }
    let start = out.len();
    let r = render_parts(out, plan, args, env);
    if r.is_err() {
        out.truncate(start);
    }
    r
}

fn render_parts(out: &mut Vec<u8>, plan: &Plan, args: &[Arg], env: Env) -> Res<()> {
    let mut args = args.iter().copied();
    let mut next = || args.next().expect("argument count was checked");
    for part in &plan.parts {
        let mut spec = match part {
            Part::Lit(s) => {
                out.extend_from_slice(s);
                continue;
            }
            Part::Spec(s) => *s,
        };
        let width = match spec.width {
            Dim::None => 0,
            Dim::Lit(n) => n,
            Dim::Star => {
                let (neg, n) = star(next(), false)?;
                if neg {
                    spec.flags |= LEFT;
                }
                n
            }
        };
        let prec = match spec.prec {
            Dim::None => None,
            Dim::Lit(n) => Some(n),
            Dim::Star => {
                let (neg, n) = star(next(), true)?;
                (!neg).then_some(n)
            }
        };
        if spec.conv == b'%' {
            out.push(b'%');
            continue;
        }
        match (spec.conv, next()) {
            (b's', Arg::Str(s)) => emit_text(out, s, spec.flags, width, prec, env.utf8),
            (b's', Arg::Num(x)) => {
                if width == 0 && prec.is_none() {
                    num::push_num(out, x, env.convfmt, env.utf8);
                } else {
                    let mut tmp = Vec::new();
                    num::push_num(&mut tmp, x, env.convfmt, env.utf8);
                    emit_text(out, &tmp, spec.flags, width, prec, env.utf8);
                }
            }
            (b'c', Arg::Str(s)) => {
                let s = if s.is_empty() {
                    b"\0"
                } else {
                    &s[..utf::step(s, 0, env.utf8)]
                };
                pad_text(out, s, 1, spec.flags, width);
            }
            // A number that is not a character is a byte.
            (b'c', Arg::Num(x)) if char_of(x).is_none() => {
                emit_num(out, x, spec, width, prec, false);
            }
            (conv, arg) => {
                let x = match arg {
                    Arg::Num(x) => x,
                    Arg::Str(s) => num::to_num(s),
                };
                let whole = matches!(conv, b'd' | b'i') && !x.is_finite();
                let x = if whole { 0.0 } else { x };
                emit_num(out, x, spec, width, prec, env.utf8);
            }
        }
        if out.len() > MAX_STR {
            return Err(TOO_LONG);
        }
    }
    Ok(())
}

/// Formats a non-integer through a user-supplied `CONVFMT`/`OFMT`. Unlike `printf`, a bad
/// format is not an error: output stops at the first part that cannot be used.
pub fn push_convfmt(out: &mut Vec<u8>, x: f64, fmt: &[u8], utf8: bool) {
    let mut used = false;
    let mut i = 0;
    while i < fmt.len() {
        let pct = memchr::memchr(b'%', &fmt[i..]).map_or(fmt.len(), |p| p + i);
        out.extend_from_slice(&fmt[i..pct]);
        if pct == fmt.len() {
            return;
        }
        let at = |i: usize| fmt.get(i).copied().unwrap_or(0);
        let mut j = pct + 1;
        if j >= fmt.len() {
            out.push(b'%');
            return;
        }
        while b"-+ #0'".contains(&at(j)) && j < fmt.len() {
            j += 1;
        }
        let digits = |mut j: usize| {
            while at(j).is_ascii_digit() {
                j += 1;
            }
            j
        };
        if at(j) == b'*' {
            return;
        }
        j = digits(j);
        if at(j) == b'$' {
            return;
        }
        if at(j) == b'.' {
            j += 1;
            if at(j) == b'*' {
                return;
            }
            j = digits(j + usize::from(at(j) == b'-'));
        }
        let dims_end = j;
        while b"lhLzjt".contains(&at(j)) && j < fmt.len() {
            j += 1;
        }
        if j >= fmt.len() {
            out.extend_from_slice(&fmt[pct..]);
            return;
        }
        i = j + 1;
        let conv = fmt[j];
        if conv == b'%' {
            out.push(b'%');
            continue;
        }
        if !is_conv(conv) || used {
            return;
        }
        used = true;
        let mut one = fmt[pct..dims_end].to_vec();
        one.push(conv);
        let Ok(plan) = compile(&one) else { return };
        let Some(Part::Spec(spec)) = plan.parts.first() else {
            return;
        };
        let lit = |d: Dim| match d {
            Dim::Lit(n) => Some(n),
            _ => None,
        };
        emit_num(
            out,
            x,
            *spec,
            lit(spec.width).unwrap_or(0),
            lit(spec.prec),
            utf8,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(fmt: &str, args: &[Arg]) -> String {
        let mut out = Vec::new();
        let env = Env {
            convfmt: b"%.6g",
            utf8: true,
        };
        match compile(fmt.as_bytes()).and_then(|p| render(&mut out, &p, args, env)) {
            Ok(()) => String::from_utf8_lossy(&out).into_owned(),
            Err(e) => format!("error: {e}"),
        }
    }

    #[test]
    fn pads_and_signs() {
        assert_eq!(
            f("[%5d|%-5d|%05d|%+d|% d]", &[Arg::Num(42.0); 5]),
            "[   42|42   |00042|+42| 42]"
        );
        assert_eq!(
            f(
                "%.3d %#o %#x %.0d|",
                &[Arg::Num(7.0), Arg::Num(8.0), Arg::Num(255.0), Arg::Num(0.0)]
            ),
            "007 010 0xff |"
        );
        assert_eq!(
            f(
                "%*.*f|%-*s|",
                &[
                    Arg::Num(8.0),
                    Arg::Num(2.0),
                    Arg::Num(3.13579),
                    Arg::Num(4.0),
                    Arg::Str(b"ab")
                ]
            ),
            "    3.14|ab  |"
        );
        assert_eq!(
            f(
                "%.2s|%3c|%c",
                &[
                    Arg::Str("éàx".as_bytes()),
                    Arg::Str("éa".as_bytes()),
                    Arg::Num(233.0)
                ]
            ),
            "éà|  é|é"
        );
        assert_eq!(
            f("%a %.1A", &[Arg::Num(1.5), Arg::Num(-10.0)]),
            "0x1.8p+0 -0X1.4P+3"
        );
    }

    #[test]
    fn a_number_that_is_no_character() {
        // `printf` writes a byte; as `OFMT` the conversion replaces it.
        assert_eq!(f("%c", &[Arg::Num(55_300.0)]), "\u{4}");
        let mut out = vec![];
        push_convfmt(&mut out, 55_300.5, b"%c", true);
        assert_eq!(out, "\u{fffd}".as_bytes());
    }

    #[test]
    fn rejects_bad_formats() {
        assert_eq!(
            f("%d %d", &[Arg::Num(1.0)]),
            "error: not enough arguments to satisfy format string"
        );
        assert_eq!(f("%", &[]), "error: incomplete printf format specifier");
        assert_eq!(f("%q", &[]), "error: weird printf conversion");
        assert_eq!(f("%1$d", &[]), "error: '$' not permitted in awk formats");
        assert_eq!(
            f("%1000001d", &[]),
            "error: printf width or precision exceeds 1000000"
        );
    }
}
