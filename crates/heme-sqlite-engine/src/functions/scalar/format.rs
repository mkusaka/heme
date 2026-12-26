use crate::*;

pub fn hex_digit(c: u8) -> i64 {
    match hex_nibble(c) {
        Some(v) => v as i64,
        None => -1,
    }
}

pub fn unhex_skips(skip: &[u8], cp: u32) -> bool {
    let mut i: u64 = 0;
    while i < skip.len() as u64 {
        let (candidate, next) = sqlite_utf8_read(skip, i);
        if candidate == cp {
            return true;
        }
        i = next;
    }
    false
}

pub fn eval_unhex(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let x = arg_at(q, row, args, 0, tmp)?;
    let has_skip = args.len() > 1;
    let y = if has_skip {
        arg_at(q, row, args, 1, tmp)?
    } else {
        Val::Null
    };
    if matches!(x, Val::Null) || (has_skip && matches!(y, Val::Null)) {
        return Ok(Val::Null);
    }
    let buf = row.buf(q, tmp);
    let mut rx = Bytes::new();
    let mut ry = Bytes::new();
    // SQLite stops at NUL in X but scans the full byte length of Y.
    let src = until_nul(arg_text(x, buf, &mut rx));
    let skip = arg_text(y, buf, &mut ry);
    let mut out = Bytes::new();
    let mut i: u64 = 0;
    while i < src.len() as u64 {
        if let Some(hi) = hex_nibble(src[i as usize]) {
            if i + 1 >= src.len() as u64 {
                return Ok(Val::Null);
            }
            let Some(lo) = hex_nibble(src[(i + 1) as usize]) else {
                return Ok(Val::Null);
            };
            out.push((hi << 4) | lo);
            i += 2;
        } else {
            let (cp, next) = sqlite_utf8_read(src, i);
            if !unhex_skips(skip, cp) {
                return Ok(Val::Null);
            }
            i = next;
        }
    }
    computed(&out, false, tmp)
}

#[inline]
pub fn check_tmp_fit(at: u64, count: u64) -> Result<(), Error> {
    if count > MAX_BUFFERED_RECORD || at > MAX_BUFFERED_RECORD || count > MAX_BUFFERED_RECORD - at {
        return Err(Error::ResourceLimit);
    };
    Ok(())
}

pub fn eval_zeroblob(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let x = arg_at(q, row, args, 0, tmp)?;
    let buf = row.buf(q, tmp);
    let mut mut_n = integer_value(x, buf);
    if mut_n < 0 {
        mut_n = 0;
    }
    let count = mut_n as u64;
    let at = tmp.len() as u64;
    check_tmp_fit(at, count)?;
    push_repeat_byte(tmp, 0, count);
    Ok(byte_value(
        false,
        at as u32,
        count as u32,
        BytesIn::Computed,
    ))
}

pub fn eval_concat(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
    sep: bool,
) -> Result<Val, Error> {
    let mut out = Bytes::new();
    let first_sep: u64 = if sep { 1 } else { 0 };
    let mut sep_bytes: Vec<u8> = Vec::new();
    if sep {
        let sval = arg_at(q, row, args, 0, tmp)?;
        if matches!(sval, Val::Null) {
            return Ok(Val::Null);
        }
        let sbuf = row.buf(q, tmp);
        let mut rsep = Bytes::new();
        let sb = arg_text(sval, sbuf, &mut rsep);
        if sb.len() as u64 > MAX_BUFFERED_RECORD {
            return Err(Error::ResourceLimit);
        }
        sep_bytes.extend_from_slice(sb);
    }
    let mut any = false;
    let mut i = first_sep;
    while i < args.len() as u64 {
        let v = arg_at(q, row, args, i, tmp)?;
        if !matches!(v, Val::Null) {
            if sep && any {
                push_bounded(&mut out, &sep_bytes)?;
            }
            let buf = row.buf(q, tmp);
            let mut rv = Bytes::new();
            let chunk = arg_text(v, buf, &mut rv);
            push_bounded(&mut out, chunk)?;
            any = true;
        }
        i += 1;
    }
    computed(&out, true, tmp)
}

/// Match `tc` against the glob `[...]` class at `p[at]` (`at < p.len()`), charging `steps` against `limit`.
/// Mirrors SQLite's `patternCompare`: an unclosed `[` returns `.None`, a leading `]` (after `[` or `[^`)
/// matches literally without starting a range, and `prior` tracks the previous literal for `a-b` ranges.
pub fn glob_bracket(
    tc: u32,
    p: &[u8],
    at: u64,
    steps: &mut u64,
    limit: u64,
) -> Result<Option<(bool, u64)>, Error> {
    if *steps > limit {
        return Err(Error::ResourceLimit);
    }
    let pos: u64 = at + 1;
    let neg = pos < p.len() as u64 && p[pos as usize] == b'^';
    let k: u64 = if neg { pos + 1 } else { pos };
    let lead_rbracket = k < p.len() as u64 && p[k as usize] == b']';
    let scan: u64 = if lead_rbracket { k + 1 } else { k };
    let avail: u64 = p.len() as u64 - scan;
    let rem: u64 = limit - *steps;
    let stop: u64 = if avail > rem {
        scan + rem
    } else {
        p.len() as u64
    };
    let close = find_byte(p, scan, stop, b']');
    if close == stop {
        if avail > rem {
            return Err(Error::ResourceLimit);
        }
        *steps += avail;
        return Ok(None);
    }
    *steps += close - scan + 1;
    if lead_rbracket {
        if *steps == limit {
            return Err(Error::ResourceLimit);
        }
        *steps += 1;
        if tc == b']' as u32 {
            return Ok(Some((!neg, close + 1)));
        }
    }
    let mut m = scan;
    let mut prior: u32 = 0;
    while m < close {
        let (cp, nxt) = sqlite_utf8_read(p, m);
        if cp == b'-' as u32 && prior > 0 && nxt < close {
            let (hi, end) = sqlite_utf8_read(p, nxt);
            if tc >= prior && tc <= hi {
                return Ok(Some((!neg, close + 1)));
            }
            prior = 0;
            m = end;
        } else {
            if *steps == limit {
                return Err(Error::ResourceLimit);
            }
            *steps += 1;
            if tc == cp {
                return Ok(Some((!neg, close + 1)));
            }
            prior = cp;
            m = nxt;
        }
    }
    Ok(Some((neg, close + 1)))
}

pub fn glob_match(t: &[u8], p: &[u8]) -> Result<bool, Error> {
    check_pattern_len(p.len() as u64)?;
    let mut ti: u64 = 0;
    let mut pi: u64 = 0;
    let mut star_p: Option<u64> = None;
    let mut star_t: u64 = 0;
    let mut steps: u64 = 0;
    let limit = pattern_step_limit(t.len() as u64, p.len() as u64);
    while ti < t.len() as u64 || pi < p.len() as u64 {
        steps += 1;
        if steps > limit {
            return Err(Error::ResourceLimit);
        }
        if pi < p.len() as u64 {
            let c = p[pi as usize];
            if c == b'*' {
                pi += 1;
                star_p = Some(pi);
                star_t = ti;
                continue;
            }
            if ti < t.len() as u64 {
                if c == b'?' {
                    ti = sqlite_utf8_step(t, ti);
                    pi += 1;
                    continue;
                }
                let (tc, next_t) = sqlite_utf8_read(t, ti);
                if c == b'[' {
                    match glob_bracket(tc, p, pi, &mut steps, limit)? {
                        Some((ok, next)) => {
                            if ok {
                                ti = next_t;
                                pi = next;
                                continue;
                            }
                        }
                        // An unclosed `[` can never match at any `*` backtrack position.
                        None => {
                            return Ok(false);
                        }
                    }
                } else {
                    let (pc, next_p) = sqlite_utf8_read(p, pi);
                    if pc == tc {
                        ti = next_t;
                        pi = next_p;
                        continue;
                    }
                }
            }
        }
        let Some(rp) = star_p else {
            return Ok(false);
        };
        if star_t >= t.len() as u64 {
            return Ok(false);
        }
        star_t = sqlite_utf8_step(t, star_t);
        ti = star_t;
        pi = rp;
    }
    Ok(true)
}

pub fn eval_glob(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let pat = arg_at(q, row, args, 0, tmp)?;
    let s = arg_at(q, row, args, 1, tmp)?;
    let buf = row.buf(q, tmp);
    let mut rp = Bytes::new();
    let raw = arg_text(pat, buf, &mut rp);
    check_pattern_len(raw.len() as u64)?;
    if matches!(pat, Val::Null) || matches!(s, Val::Null) {
        return Ok(Val::Null);
    }
    let mut rs = Bytes::new();
    let t = until_nul(arg_text(s, buf, &mut rs));
    Ok(truth_int(glob_match(t, until_nul(raw))?))
}

pub fn eval_like_fn(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let pat = arg_at(q, row, args, 0, tmp)?;
    let s = arg_at(q, row, args, 1, tmp)?;
    let esc = if args.len() > 2 {
        arg_at(q, row, args, 2, tmp)?
    } else {
        Val::Null
    };
    let buf = row.buf(q, tmp);
    let mut rp = Bytes::new();
    let pat_b = arg_text(pat, buf, &mut rp);
    check_pattern_len(pat_b.len() as u64)?;
    let mut re = Bytes::new();
    let e = if args.len() > 2 {
        if matches!(esc, Val::Null) {
            return Ok(Val::Null);
        }
        until_nul(arg_text(esc, buf, &mut re))
    } else {
        &b""[..]
    };
    if args.len() > 2 && (e.is_empty() || sqlite_utf8_step(e, 0) != e.len() as u64) {
        return Err(Error::Unsupported);
    }
    if matches!(pat, Val::Null) || matches!(s, Val::Null) {
        return Ok(Val::Null);
    }
    let mut rs = Bytes::new();
    Ok(truth_int(like_match(
        until_nul(arg_text(s, buf, &mut rs)),
        until_nul(pat_b),
        e,
    )?))
}

pub fn eval_unicode(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let x = arg_at(q, row, args, 0, tmp)?;
    if matches!(x, Val::Null) {
        return Ok(Val::Null);
    }
    let buf = row.buf(q, tmp);
    let mut rx = Bytes::new();
    let s = until_nul(arg_text(x, buf, &mut rx));
    if s.is_empty() {
        return Ok(Val::Null);
    }
    Ok(Val::Int(sqlite_utf8_read(s, 0).0 as i64))
}

pub fn random_word(seed: u64) -> u64 {
    splitmix_mix(seed.wrapping_add(SPLITMIX_GAMMA))
}

pub fn eval_core(
    q: &Query,
    row: RowView<'_>,
    f: CoreFn,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    match f {
        CoreFn::Substr => eval_substr(q, row, args, tmp),
        CoreFn::Instr => eval_instr(q, row, args, tmp),
        CoreFn::Replace => eval_replace(q, row, args, tmp),
        CoreFn::Trim => eval_trim(q, row, args, tmp, TrimSides::Both),
        CoreFn::LTrim => eval_trim(q, row, args, tmp, TrimSides::Left),
        CoreFn::RTrim => eval_trim(q, row, args, tmp, TrimSides::Right),
        CoreFn::Round => eval_round(q, row, args, tmp),
        CoreFn::Sign => eval_sign(q, row, args, tmp),
        CoreFn::Quote => eval_quote(q, row, args, tmp),
        CoreFn::Unhex => eval_unhex(q, row, args, tmp),
        CoreFn::Zeroblob => eval_zeroblob(q, row, args, tmp),
        CoreFn::Likely | CoreFn::Unlikely => arg_at(q, row, args, 0, tmp),
        CoreFn::Likelihood => arg_at(q, row, args, 0, tmp),
        CoreFn::Printf => eval_printf(q, row, args, tmp),
        CoreFn::Concat => eval_concat(q, row, args, tmp, false),
        CoreFn::ConcatWs => eval_concat(q, row, args, tmp, true),
        CoreFn::Glob => eval_glob(q, row, args, tmp),
        CoreFn::FtsMatch => Err(Error::Unsupported),
        CoreFn::FtsCheck => fts_check_missing(q, row, args, tmp),
        CoreFn::Like => eval_like_fn(q, row, args, tmp),
        CoreFn::Unicode => eval_unicode(q, row, args, tmp),
        CoreFn::Changes => Ok(Val::Int(row.sql.changes)),
        CoreFn::TotalChanges => Ok(Val::Int(row.sql.total_changes)),
        CoreFn::LastInsertRowid => Ok(Val::Int(row.sql.last_insert_rowid)),
        CoreFn::SqliteVersion => computed(b"3.55.0", true, tmp),
        CoreFn::Random => {
            let seed: u64 =
                clock_mono_ns() ^ (clock_wall_ns() as u64).wrapping_mul(0x9e3779b97f4a7c15);
            Ok(Val::Int(random_word(seed) as i64))
        }
        CoreFn::RandomBlob => {
            let nval = arg_at(q, row, args, 0, tmp)?;
            let nbuf = row.buf(q, tmp);
            let mut mut_n: i64 = if matches!(nval, Val::Null) {
                1
            } else {
                integer_value(nval, nbuf)
            };
            if mut_n < 1 {
                mut_n = 1;
            }
            let count = mut_n as u64;
            let at = tmp.len() as u64;
            check_tmp_fit(at, count)?;
            let mut seed: u64 =
                clock_mono_ns() ^ (clock_wall_ns() as u64).wrapping_mul(0x9e3779b97f4a7c15);
            let _ = write_spare(tmp, count, |sw: &mut SpareWriter| {
                let mut k: u64 = 0;
                while k + 8 <= count {
                    seed = seed.wrapping_add(SPLITMIX_GAMMA);
                    let w = splitmix_mix(seed);
                    sw.push((w >> 56u64) as u8);
                    sw.push((w >> 48u64) as u8);
                    sw.push((w >> 40u64) as u8);
                    sw.push((w >> 32u64) as u8);
                    sw.push((w >> 24u64) as u8);
                    sw.push((w >> 16u64) as u8);
                    sw.push((w >> 8u64) as u8);
                    sw.push(w as u8);
                    k += 8;
                }
                if k < count {
                    seed = seed.wrapping_add(SPLITMIX_GAMMA);
                    let w = splitmix_mix(seed);
                    let rem: u64 = count - k;
                    for j in 0u64..rem {
                        sw.push((w >> ((7 - j) * 8)) as u8);
                    }
                }
            });
            Ok(byte_value(
                false,
                at as u32,
                count as u32,
                BytesIn::Computed,
            ))
        }
        CoreFn::Soundex => eval_soundex(q, row, args, tmp),
    }
}

pub fn soundex_digit(c: u8) -> u8 {
    let u = c.to_ascii_uppercase();
    if u == b'B' || u == b'F' || u == b'P' || u == b'V' {
        return 1;
    }
    if u == b'C'
        || u == b'G'
        || u == b'J'
        || u == b'K'
        || u == b'Q'
        || u == b'S'
        || u == b'X'
        || u == b'Z'
    {
        return 2;
    }
    if u == b'D' || u == b'T' {
        return 3;
    }
    if u == b'L' {
        return 4;
    }
    if u == b'M' || u == b'N' {
        return 5;
    }
    if u == b'R' {
        return 6;
    }
    0
}

pub fn eval_soundex(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let x = arg_at(q, row, args, 0, tmp)?;
    if matches!(x, Val::Null) {
        return computed(b"?000", true, tmp);
    }
    let buf = row.buf(q, tmp);
    let mut rx = Bytes::new();
    let s = until_nul(arg_text(x, buf, &mut rx));
    let mut out = Bytes::with_capacity(4);
    let mut i: u64 = 0;
    let mut started = false;
    let mut prev: u8 = 0;
    while i < s.len() as u64 && out.len() < 4 {
        let c = s[i as usize];
        let letter = (c >= b'A' && c <= b'Z') || (c >= b'a' && c <= b'z');
        if !letter {
            i += 1;
            continue;
        }
        let upc = c.to_ascii_uppercase();
        if !started {
            out.push(upc);
            prev = soundex_digit(c);
            started = true;
        } else {
            let d = soundex_digit(c);
            if d != 0 && d != prev {
                out.push(b'0' + d);
            }
            if !(upc == b'H' || upc == b'W') {
                prev = d;
            }
        }
        i += 1;
    }
    if !started {
        return computed(b"?000", true, tmp);
    }
    while out.len() < 4 {
        out.push(b'0');
    }
    computed(&out, true, tmp)
}

// ---- mathematical functions ---------------------------------------------------
pub const LN2: f64 = std::f64::consts::LN_2;

pub fn math_result(f: f64) -> Val {
    if f.is_nan() { Val::Null } else { Val::Real(f) }
}

/// Coerce `v` with SQLite's `sqlite3_value_numeric_type` rules for `ceil` /
/// `ceiling` / `floor` / `trunc`: INTEGER stays INTEGER, REAL stays REAL, TEXT
/// parses as a whole INTEGER or REAL (with no NUL bytes), and NULL or BLOB
/// yields `.None`.
pub fn math_int_or_real(v: Val, buf: Buf<'_>) -> Option<Val> {
    if matches!(v, Val::Null) || class_rank(v) == 3 {
        return None;
    }
    if let Val::Int(i) = v {
        return Some(Val::Int(i));
    }
    if let Val::Real(f) = v {
        return if f.is_nan() { None } else { Some(Val::Real(f)) };
    }
    let b = val_bytes(v, buf);
    if find_byte(b, 0, b.len() as u64, 0) != b.len() as u64 {
        return None;
    }
    let (start, end, tail) = numeric_bounds(b);
    if end == start || tail < b.len() as u64 {
        return None;
    }
    let sign: u64 = if b[start as usize] == b'+' {
        start + 1
    } else {
        start
    };
    let raw = &b[sign as usize..end as usize];
    let s = std::str::from_utf8(raw).unwrap_or_default();
    if let Some(i) = parse_i64_opt(s) {
        return Some(Val::Int(i));
    }
    if let Some(f) = parse_f64_opt(s) {
        return if f.is_nan() { None } else { Some(Val::Real(f)) };
    }
    // SQLite accepts leading-dot and trailing-dot decimals (e.g. '.5', '-.5', '5.')
    // that strict float parsers reject without an adjacent '0'.
    let mut patched = Bytes::with_capacity(raw.len() + 2);
    let p0: u64 = if !raw.is_empty() && raw[0] == b'-' {
        patched.push(b'-');
        1
    } else {
        0
    };
    if p0 < raw.len() as u64 && raw[p0 as usize] == b'.' {
        patched.push(b'0');
    }
    for idx in p0..raw.len() as u64 {
        let ch = raw[idx as usize];
        if (ch == b'e' || ch == b'E') && idx > p0 && raw[(idx - 1) as usize] == b'.' {
            patched.push(b'0');
        }
        patched.push(ch);
    }
    if raw.len() as u64 > p0 && raw[raw.len() - 1] == b'.' {
        patched.push(b'0');
    }
    let ps = std::str::from_utf8(&patched).unwrap_or_default();
    if let Some(f) = parse_f64_opt(ps) {
        return if f.is_nan() { None } else { Some(Val::Real(f)) };
    }
    None
}

pub fn eval_math(
    q: &Query,
    row: RowView<'_>,
    f: MathFn,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    if matches!(f, MathFn::Pi) {
        return Ok(Val::Real(std::f64::consts::PI));
    }
    if matches!(f, MathFn::Atan2)
        || matches!(f, MathFn::Mod)
        || matches!(f, MathFn::Pow)
        || (matches!(f, MathFn::Log) && args.len() == 2)
    {
        let a = arg_at(q, row, args, 0, tmp)?;
        let b = arg_at(q, row, args, 1, tmp)?;
        let buf = row.buf(q, tmp);
        let Some(x) = val_real_whole(a, buf) else {
            return Ok(Val::Null);
        };
        let Some(y) = val_real_whole(b, buf) else {
            return Ok(Val::Null);
        };
        if x.is_nan() || y.is_nan() {
            return Ok(Val::Null);
        }
        if matches!(f, MathFn::Atan2) {
            return Ok(math_result(heme_math::atan2(x, y)));
        }
        if matches!(f, MathFn::Pow) {
            return Ok(math_result(heme_math::pow(x, y)));
        }
        if matches!(f, MathFn::Mod) {
            if y == 0.0 {
                return Ok(Val::Null);
            }
            return Ok(math_result(x % y));
        }
        // log(base, x)
        if x <= 0.0 || x == 1.0 || y <= 0.0 {
            return Ok(Val::Null);
        }
        return Ok(math_result(heme_math::ln(y) / heme_math::ln(x)));
    }
    let av = arg_at(q, row, args, 0, tmp)?;
    let buf = row.buf(q, tmp);
    if matches!(f, MathFn::Ceil) || matches!(f, MathFn::Floor) || matches!(f, MathFn::Trunc) {
        let Some(nv) = math_int_or_real(av, buf) else {
            return Ok(Val::Null);
        };
        if let Val::Int(i) = nv {
            return Ok(Val::Int(i));
        }
        let Val::Real(xf) = nv else {
            return Ok(Val::Null);
        };
        let rf = match f {
            MathFn::Ceil => xf.ceil(),
            MathFn::Floor => xf.floor(),
            _ => xf.trunc(),
        };
        return Ok(math_result(rf));
    }
    let Some(x) = val_real_whole(av, buf) else {
        return Ok(Val::Null);
    };
    if x.is_nan() {
        return Ok(Val::Null);
    }
    let r = match f {
        MathFn::Acos => {
            if x < -1.0 || x > 1.0 {
                return Ok(Val::Null);
            } else {
                heme_math::acos(x)
            }
        }
        MathFn::Acosh => {
            if x < 1.0 {
                return Ok(Val::Null);
            } else if x >= 1.0e8 {
                heme_math::ln(x) + LN2
            } else {
                let t = x - 1.0;
                heme_math::log1p(t + (2.0 * t + t * t).sqrt())
            }
        }
        MathFn::Asin => {
            if x < -1.0 || x > 1.0 {
                return Ok(Val::Null);
            } else {
                heme_math::asin(x)
            }
        }
        MathFn::Asinh => {
            let ax = x.abs();
            if ax < 1.0e-8 {
                x
            } else {
                let res = if ax >= 1.0e8 {
                    heme_math::ln(ax) + LN2
                } else {
                    let sq = ax * ax;
                    heme_math::log1p(ax + sq / ((sq + 1.0).sqrt() + 1.0))
                };
                res.copysign(x)
            }
        }
        MathFn::Atan => heme_math::atan(x),
        MathFn::Atanh => {
            if x <= -1.0 || x >= 1.0 {
                return Ok(Val::Null);
            } else {
                let ax = x.abs();
                (0.5 * heme_math::log1p((2.0 * ax) / (1.0 - ax))).copysign(x)
            }
        }
        MathFn::Ceil => x.ceil(),
        MathFn::Cos => heme_math::cos(x),
        MathFn::Cosh => heme_math::cosh(x),
        MathFn::Degrees => x * 57.29577951308232,
        MathFn::Exp => heme_math::exp(x),
        MathFn::Floor => x.floor(),
        MathFn::Ln => {
            if x <= 0.0 {
                return Ok(Val::Null);
            } else {
                heme_math::ln(x)
            }
        }
        MathFn::Log => {
            if x <= 0.0 {
                return Ok(Val::Null);
            } else {
                heme_math::log10(x)
            }
        }
        MathFn::Log10 => {
            if x <= 0.0 {
                return Ok(Val::Null);
            } else {
                heme_math::log10(x)
            }
        }
        MathFn::Log2 => {
            if x <= 0.0 {
                return Ok(Val::Null);
            } else {
                heme_math::log2(x)
            }
        }
        MathFn::Radians => x * 0.017453292519943295,
        MathFn::Sin => heme_math::sin(x),
        MathFn::Sinh => heme_math::sinh(x),
        MathFn::Sqrt => {
            if x < 0.0 {
                return Ok(Val::Null);
            } else {
                x.sqrt()
            }
        }
        MathFn::Tan => heme_math::tan(x),
        MathFn::Tanh => heme_math::tanh(x),
        MathFn::Trunc => x.trunc(),
        _ => return Ok(Val::Null),
    };
    Ok(math_result(r))
}

// ---- printf/format ------------------------------------------------------------
pub fn push_u64_digits(out: &mut Bytes, v: u64) {
    if v == 0 {
        out.push(b'0');
        return;
    }
    push_u64_text(out, v);
}

pub fn push_u64_base(out: &mut Bytes, v: u64, base: u64, upper_hex: bool) {
    if v == 0 {
        out.push(b'0');
        return;
    }
    let mut tmp = [0; 67];
    let mut n: u64 = 0;
    let mut x = v;
    while x > 0 {
        let d: u64 = x % base;
        x /= base;
        let c: u8 = if d < 10 {
            48 + d as u8
        } else if upper_hex {
            65 + (d - 10) as u8
        } else {
            97 + (d - 10) as u8
        };
        tmp[n as usize] = c;
        n += 1;
    }
    while n > 0 {
        n -= 1;
        out.push(tmp[n as usize]);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldPad {
    Right,
    Left,
    Zero,
}

pub fn emit_field(
    out: &mut Bytes,
    prefix: &[u8],
    body: &[u8],
    width: u64,
    pad_mode: FieldPad,
) -> Result<(), Error> {
    let total: u64 = prefix.len() as u64 + body.len() as u64;
    let needed: u64 = if total >= width { total } else { width };
    if needed > MAX_BUFFERED_RECORD || out.len() as u64 > MAX_BUFFERED_RECORD - needed {
        return Err(Error::ResourceLimit);
    }
    if total >= width {
        out.extend_from_slice(prefix);
        out.extend_from_slice(body);
        return Ok(());
    }
    let pad: u64 = width - total;
    if matches!(pad_mode, FieldPad::Left) {
        out.extend_from_slice(prefix);
        out.extend_from_slice(body);
        push_repeat_byte(out, b' ', pad);
        Ok(())
    } else if matches!(pad_mode, FieldPad::Zero) {
        out.extend_from_slice(prefix);
        push_repeat_byte(out, b'0', pad);
        out.extend_from_slice(body);
        Ok(())
    } else {
        push_repeat_byte(out, b' ', pad);
        out.extend_from_slice(prefix);
        out.extend_from_slice(body);
        Ok(())
    }
}

pub fn emit_field_measured(
    out: &mut Bytes,
    body: &[u8],
    width: u64,
    measured: u64,
    left: bool,
) -> Result<(), Error> {
    let pad: u64 = if width > measured {
        width - measured
    } else {
        0
    };
    if body.len() as u64 > MAX_BUFFERED_RECORD
        || pad > MAX_BUFFERED_RECORD - body.len() as u64
        || out.len() as u64 > MAX_BUFFERED_RECORD - (body.len() as u64 + pad)
    {
        return Err(Error::ResourceLimit);
    }
    if !left {
        push_repeat_byte(out, b' ', pad);
    }
    out.extend_from_slice(body);
    if left {
        push_repeat_byte(out, b' ', pad);
    };
    Ok(())
}

pub fn push_grouped_digits(
    out: &mut Bytes,
    raw: &[u8],
    min_digits: u64,
    comma: bool,
) -> Result<(), Error> {
    let dlen: u64 = if (raw.len() as u64) < min_digits {
        min_digits
    } else {
        raw.len() as u64
    };
    let commas: u64 = if comma && dlen > 3 { (dlen - 1) / 3 } else { 0 };
    if dlen > MAX_BUFFERED_RECORD
        || commas > MAX_BUFFERED_RECORD - dlen
        || out.len() as u64 > MAX_BUFFERED_RECORD - (dlen + commas)
    {
        return Err(Error::ResourceLimit);
    }
    let lead: u64 = dlen - raw.len() as u64;
    for k in 0..dlen {
        if comma && k > 0 && (dlen - k) % 3 == 0 {
            out.push(b',');
        }
        out.push(if k < lead {
            b'0'
        } else {
            raw[(k - lead) as usize]
        });
    }
    Ok(())
}

/// Applies SQLite's `!` (`flag_altform2`) trimming to a finite formatted float body:
/// strips trailing fractional zeros while keeping `.0` when no fractional digit remains.
pub fn apply_float_alt2(body: &[u8]) -> Result<Option<Bytes>, Error> {
    let mut exp_at = body.len() as u64;
    let mut dot_at: Option<u64> = None;
    for k in 0..body.len() as u64 {
        let ch = body[k as usize];
        if ch == b'e' || ch == b'E' {
            exp_at = k;
            break;
        }
        if ch == b'.' && dot_at.is_none() {
            dot_at = Some(k);
        }
    }
    let mut mant_end = exp_at;
    let mut add_dot = true;
    let mut add_zero = true;
    if let Some(d) = dot_at {
        add_dot = false;
        while mant_end > d + 1 && body[(mant_end - 1) as usize] == b'0' {
            mant_end -= 1;
        }
        add_zero = mant_end == d + 1;
    }
    if !add_dot && !add_zero && mant_end == exp_at {
        return Ok(None);
    }
    let extra: u64 = (if add_dot { 1 } else { 0 }) + (if add_zero { 1 } else { 0 });
    let exp_len: u64 = body.len() as u64 - exp_at;
    let kept: u64 = mant_end + exp_len;
    if kept > MAX_BUFFERED_RECORD || extra > MAX_BUFFERED_RECORD - kept {
        return Err(Error::ResourceLimit);
    }
    let mut out = Bytes::with_capacity((kept + extra) as usize);
    out.extend_from_slice(&body[..mant_end as usize]);
    if add_dot {
        out.push(b'.');
    }
    if add_zero {
        out.push(b'0');
    }
    out.extend_from_slice(&body[exp_at as usize..body.len()]);
    Ok(Some(out))
}

pub fn group_float_int(body: &[u8]) -> Result<Option<Bytes>, Error> {
    let mut int_len = body.len() as u64;
    for k in 0..body.len() as u64 {
        let ch = body[k as usize];
        if ch == b'e' || ch == b'E' {
            return Ok(None);
        }
        if ch == b'.' {
            int_len = k;
            break;
        }
    }
    if int_len <= 3 {
        return Ok(None);
    }
    let commas: u64 = (int_len - 1) / 3;
    if body.len() as u64 > MAX_BUFFERED_RECORD || commas > MAX_BUFFERED_RECORD - body.len() as u64 {
        return Err(Error::ResourceLimit);
    }
    let mut grouped = Bytes::with_capacity((body.len() as u64 + commas) as usize);
    push_grouped_digits(&mut grouped, &body[..int_len as usize], int_len, true)?;
    grouped.extend_from_slice(&body[int_len as usize..body.len()]);
    Ok(Some(grouped))
}

/// Decodes one UTF-8 character with SQLite's `sqlite3Utf8Read` rule and returns
/// `(codepoint, next_offset)`. Bytes below `0xC0` return directly; lead bytes
/// `>= 0xC0` absorb trailing `0x80..0xBF` bytes with 32-bit wrapping and map
/// `< 0x80` and surrogates to `0xFFFD`.
#[inline]
pub fn sqlite_utf8_read(s: &[u8], at: u64) -> (u32, u64) {
    let lead = s[at as usize];
    let mut i: u64 = at.wrapping_add(1);
    if lead < 0xC0 {
        return (lead as u32, i);
    }
    let init: u8 = if lead < 0xE0 {
        lead & 0x1F
    } else if lead < 0xF0 {
        lead & 0x0F
    } else if lead < 0xF8 {
        lead & 0x07
    } else if lead < 0xFC {
        lead & 0x03
    } else if lead < 0xFE {
        lead & 0x01
    } else {
        0
    };
    let mut c = init as u32;
    while i < s.len() as u64 && (s[i as usize] & 0xC0) == 0x80 {
        c = (c << 6u32).wrapping_add((s[i as usize] & 0x3F) as u32);
        i = i.wrapping_add(1);
    }
    if c < 0x80 || (c & 0xFFFF_F800) == 0xD800 {
        c = 0xFFFD;
    }
    (c, i)
}

/// Advances past one UTF-8 character using SQLite's `SQLITE_SKIP_UTF8` rule:
/// consumes 1 byte, and when that byte is `>= 0xC0`, skips trailing continuation bytes.
pub fn sqlite_utf8_step(s: &[u8], at: u64) -> u64 {
    if at >= s.len() as u64 {
        return s.len() as u64;
    }
    let lead = s[at as usize];
    let mut i: u64 = at + 1;
    if lead >= 0xC0 {
        while i < s.len() as u64 && (s[i as usize] & 0xC0) == 0x80 {
            i += 1;
        }
    }
    i
}

pub fn printf_slice_end(s: &[u8], limit: Option<u64>, by_char: bool) -> u64 {
    let Some(prec) = limit else {
        return s.len() as u64;
    };
    if !by_char {
        return if prec < s.len() as u64 {
            prec
        } else {
            s.len() as u64
        };
    }
    let mut at: u64 = 0;
    let mut rem = prec;
    while rem > 0 && at < s.len() as u64 {
        at = sqlite_utf8_step(s, at);
        rem -= 1;
    }
    at
}

pub fn push_exp_suffix(out: &mut Bytes, exp: i64, upper: bool) {
    out.push(if upper { b'E' } else { b'e' });
    let ae: i64 = if exp < 0 { 0 - exp } else { exp };
    out.push(if exp < 0 { b'-' } else { b'+' });
    if ae < 10 {
        out.push(b'0');
    }
    push_u64_text(out, ae as u64);
}

/// Append `x` with exactly `decimals` digits after the point, half away from zero, as
/// `fmt_f64_fixed` writes it. `x * 10^decimals` is below 2^113 before the shift, so the
/// rounding is exact.
pub fn push_f64_fixed(out: &mut Bytes, x: f64, decimals: u64) {
    let p = decimals.min(18) as usize;
    let bits = x.to_bits();
    let shift = 1075 - (bits >> 52 & 0x7ff) as i64;
    if shift < 1 {
        // An integer of 2^52 or more, an infinity or NaN.
        out.extend_from_slice(fmt_f64_fixed(x, decimals).as_bytes());
        return;
    }
    let unit = 10u64.pow(p as u32);
    // Past 113 bits (zero and the subnormals too) every value rounds to zero.
    let q: u128 = if shift > 113 {
        0
    } else {
        let m = bits & ((1 << 52) - 1) | 1 << 52;
        (u128::from(m) * u128::from(unit) + (1 << (shift - 1))) >> shift
    };
    let (whole, part) = match u64::try_from(q) {
        Ok(q) => (q / unit, q % unit),
        Err(_) => ((q / u128::from(unit)) as u64, (q % u128::from(unit)) as u64),
    };
    if bits >> 63 != 0 {
        out.push(b'-');
    }
    push_u64_text(out, whole);
    if p > 0 {
        let mut buf = [b'.'; 19];
        let mut left = part;
        for d in buf[1..=p].iter_mut().rev() {
            *d = b'0' + (left % 10) as u8;
            left /= 10;
        }
        out.extend_from_slice(&buf[..=p]);
    }
}

pub fn exp_body(mag: f64, prec: u64, upper: bool, out: &mut Bytes) {
    let p: u64 = if prec > 18 { 18 } else { prec };
    if mag == 0.0 {
        out.push(b'0');
        if p > 0 {
            out.push(b'.');
            push_repeat_byte(out, b'0', p);
        }
        push_exp_suffix(out, 0, upper);
        return;
    }
    let mut scaled = mag;
    let mut exp: i64 = 0;
    while scaled >= 10.0 {
        scaled /= 10.0;
        exp += 1;
    }
    while scaled < 1.0 {
        scaled *= 10.0;
        exp -= 1;
    }
    let start = out.len();
    push_f64_fixed(out, scaled, p);
    if out[start..].starts_with(b"10") {
        scaled /= 10.0;
        exp += 1;
        out.truncate(start);
        push_f64_fixed(out, scaled, p);
    }
    push_exp_suffix(out, exp, upper);
}

pub fn sci_digits(mag: f64, sig: u64) -> (Bytes, i64) {
    let mut digits = Bytes::new();
    let p: u64 = if sig > 18 {
        18
    } else if sig == 0 {
        1
    } else {
        sig
    };
    if mag == 0.0 {
        push_repeat_byte(&mut digits, b'0', p);
        return (digits, 0);
    }
    let mut scaled = mag;
    let mut exp: i64 = 0;
    while scaled >= 10.0 {
        scaled /= 10.0;
        exp += 1;
    }
    while scaled < 1.0 {
        scaled *= 10.0;
        exp -= 1;
    }
    let mut sb = Bytes::new();
    push_f64_fixed(&mut sb, scaled, p - 1);
    if sb.starts_with(b"10") {
        scaled /= 10.0;
        exp += 1;
        sb.clear();
        push_f64_fixed(&mut sb, scaled, p - 1);
    }
    for &c in sb.iter() {
        if c != b'.' && (digits.len() as u64) < p {
            digits.push(c);
        }
    }
    while (digits.len() as u64) < p {
        digits.push(b'0');
    }
    (digits, exp)
}

pub fn trim_float_zeros(b: &mut Bytes) {
    let dot = 'find_1: {
        for &c in b.iter() {
            if c == b'.' {
                break 'find_1 true;
            }
        }
        false
    };
    if !dot {
        return;
    }
    while !b.is_empty() && b[b.len() - 1] == b'0' {
        b.truncate(b.len() - 1);
    }
    if !b.is_empty() && b[b.len() - 1] == b'.' {
        b.truncate(b.len() - 1);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumAlt {
    Plain,
    Alt,
}

pub fn general_body(mag: f64, prec: u64, upper: bool, alt: NumAlt, out: &mut Bytes) {
    let sig: u64 = if prec == 0 {
        1
    } else if prec > 18 {
        18
    } else {
        prec
    };
    let (digits, exp) = sci_digits(mag, sig);
    let sci = exp < -4 || exp >= sig as i64;
    let mut body = Bytes::new();
    if sci {
        body.push(digits[0]);
        if sig > 1 || matches!(alt, NumAlt::Alt) {
            body.push(b'.');
            for i in 1..sig {
                body.push(digits[i as usize]);
            }
        }
        if !matches!(alt, NumAlt::Alt) {
            trim_float_zeros(&mut body);
        }
        push_exp_suffix(&mut body, exp, upper);
    } else {
        if exp >= 0 {
            let int_digits = (exp + 1) as u64;
            if int_digits >= sig {
                for i in 0..sig {
                    body.push(digits[i as usize]);
                }
                for _ in sig..int_digits {
                    body.push(b'0');
                }
                if matches!(alt, NumAlt::Alt) {
                    body.push(b'.');
                }
            } else {
                for i in 0..int_digits {
                    body.push(digits[i as usize]);
                }
                body.push(b'.');
                for i in int_digits..sig {
                    body.push(digits[i as usize]);
                }
            }
        } else {
            body.push(b'0');
            body.push(b'.');
            push_repeat_byte(&mut body, b'0', (0 - exp - 1) as u64);
            for i in 0..sig {
                body.push(digits[i as usize]);
            }
        }
        if !matches!(alt, NumAlt::Alt) {
            trim_float_zeros(&mut body);
        }
    }
    out.extend_from_slice(&body);
}

pub fn printf_real(v: Val, buf: Buf<'_>) -> f64 {
    if matches!(v, Val::Null) {
        return 0.0;
    }
    real_of(numeric(v, buf))
}

pub fn eval_printf(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let fval = arg_at(q, row, args, 0, tmp)?;
    if matches!(fval, Val::Null) {
        return Ok(Val::Null);
    }
    let mut fmt_owned: Vec<u8> = Vec::new();
    {
        let fbuf = row.buf(q, tmp);
        let mut fmt_render = Bytes::new();
        fmt_owned.extend_from_slice(until_nul(arg_text(fval, fbuf, &mut fmt_render)));
    }
    let fmt = &fmt_owned;
    let mut out = Bytes::new();
    let mut i: u64 = 0;
    let mut argi: u64 = 1;
    // Emptied for every conversion, so that only the first one allocates.
    let mut body = Bytes::new();
    let mut prefix = Bytes::new();
    let mut raw = Bytes::new();
    while i < fmt.len() as u64 {
        let c = fmt[i as usize];
        if c != b'%' || i + 1 == fmt.len() as u64 {
            if out.len() as u64 >= MAX_BUFFERED_RECORD {
                return Err(Error::ResourceLimit);
            }
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        let mut left = false;
        let mut plus = false;
        let mut space = false;
        let mut zero = false;
        let mut alt = false;
        let mut alt2 = false;
        let mut comma = false;
        loop {
            if i >= fmt.len() as u64 {
                break;
            }
            let fc = fmt[i as usize];
            if fc == b'-' {
                left = true;
                i += 1;
            } else if fc == b'+' {
                plus = true;
                i += 1;
            } else if fc == b' ' {
                space = true;
                i += 1;
            } else if fc == b'0' {
                zero = true;
                i += 1;
            } else if fc == b'#' {
                alt = true;
                i += 1;
            } else if fc == b'!' {
                alt2 = true;
                i += 1;
            } else if fc == b',' {
                comma = true;
                i += 1;
            } else {
                break;
            }
        }
        let mut width: u64 = 0;
        if i < fmt.len() as u64 && fmt[i as usize] == b'*' {
            i += 1;
            let wv = arg_at(q, row, args, argi, tmp)?;
            argi += 1;
            let wb = row.buf(q, tmp);
            let w = integer_value(wv, wb);
            if w < 0 {
                left = true;
                if w == i64::MIN {
                    return Err(Error::ResourceLimit);
                }
                let mag = (0 - w) as u64;
                if mag > MAX_BUFFERED_RECORD {
                    return Err(Error::ResourceLimit);
                }
                width = mag;
            } else {
                let mag = w as u64;
                if mag > MAX_BUFFERED_RECORD {
                    return Err(Error::ResourceLimit);
                }
                width = mag;
            }
        } else {
            while i < fmt.len() as u64 && is_digit(fmt[i as usize]) {
                let d = (fmt[i as usize] - b'0') as u64;
                if width > (MAX_BUFFERED_RECORD - d) / 10 {
                    return Err(Error::ResourceLimit);
                }
                width = width * 10 + d;
                i += 1;
            }
        }
        let mut has_prec = false;
        let mut prec: u64 = 0;
        if i < fmt.len() as u64 && fmt[i as usize] == b'.' {
            i += 1;
            has_prec = true;
            if i < fmt.len() as u64 && fmt[i as usize] == b'*' {
                i += 1;
                let pv = arg_at(q, row, args, argi, tmp)?;
                argi += 1;
                let pb = row.buf(q, tmp);
                let p = integer_value(pv, pb);
                if p == i64::MIN {
                    prec = 0;
                } else {
                    let mag: u64 = if p < 0 { (0 - p) as u64 } else { p as u64 };
                    if mag > MAX_BUFFERED_RECORD {
                        return Err(Error::ResourceLimit);
                    }
                    prec = mag;
                }
            } else {
                while i < fmt.len() as u64 && is_digit(fmt[i as usize]) {
                    let d = (fmt[i as usize] - b'0') as u64;
                    if prec > (MAX_BUFFERED_RECORD - d) / 10 {
                        return Err(Error::ResourceLimit);
                    }
                    prec = prec * 10 + d;
                    i += 1;
                }
            }
        }
        if i < fmt.len() as u64 && fmt[i as usize] == b'l' {
            i += 1;
            if i < fmt.len() as u64 && fmt[i as usize] == b'l' {
                i += 1;
            }
        }
        if i >= fmt.len() as u64 {
            break;
        }
        let conv = fmt[i as usize];
        i += 1;
        if conv == b'n' {
            continue;
        }
        if conv == b'%' {
            emit_field_measured(&mut out, b"%", width, 1, left)?;
            continue;
        }
        let v = arg_at(q, row, args, argi, tmp)?;
        argi += 1;
        let buf = row.buf(q, tmp);
        body.clear();
        prefix.clear();
        raw.clear();
        let mut_zero = zero;
        if conv == b'd' || conv == b'i' || conv == b'u' {
            let n = integer_value(v, buf);
            let neg = (conv == b'd' || conv == b'i') && n < 0;
            let mag: u64 = if neg {
                (0 - (n + 1)) as u64 + 1
            } else if conv == b'u' {
                n as u64
            } else {
                if n < 0 {
                    (0 - (n + 1)) as u64 + 1
                } else {
                    n as u64
                }
            };
            if neg {
                prefix.push(b'-');
            } else if conv != b'u' && plus {
                prefix.push(b'+');
            } else if conv != b'u' && space {
                prefix.push(b' ');
            }
            push_u64_digits(&mut raw, mag);
            let mut min_digits: u64 = if has_prec { prec } else { 1 };
            if mut_zero && width > prefix.len() as u64 {
                let zw: u64 = width - prefix.len() as u64;
                if zw > min_digits {
                    min_digits = zw;
                }
            }
            push_grouped_digits(&mut body, &raw, min_digits, comma)?;
            emit_field(
                &mut out,
                &prefix,
                &body,
                width,
                if left {
                    FieldPad::Left
                } else {
                    FieldPad::Right
                },
            )?;
        } else if conv == b'x' || conv == b'X' || conv == b'p' || conv == b'o' {
            let n = integer_value(v, buf);
            let mag = n as u64;
            let base: u64 = if conv == b'o' { 8 } else { 16 };
            let upper_hex = conv == b'X' || conv == b'p';
            if has_prec {
                push_u64_base(&mut raw, mag, base, upper_hex);
                if (raw.len() as u64) < prec {
                    if prec > MAX_BUFFERED_RECORD {
                        return Err(Error::ResourceLimit);
                    }
                    for _ in raw.len() as u64..prec {
                        body.push(b'0');
                    }
                }
                body.extend_from_slice(&raw);
            } else {
                push_u64_base(&mut body, mag, base, upper_hex);
            }
            if alt && mag != 0 {
                prefix.push(b'0');
                if conv != b'o' {
                    prefix.push(if conv == b'X' { b'X' } else { b'x' });
                }
            }
            let pad_mode = if mut_zero {
                FieldPad::Zero
            } else if left {
                FieldPad::Left
            } else {
                FieldPad::Right
            };
            emit_field(&mut out, &prefix, &body, width, pad_mode)?;
        } else if conv == b'f' || conv == b'e' || conv == b'E' || conv == b'g' || conv == b'G' {
            let x = printf_real(v, buf);
            let neg = x < 0.0;
            let mag = x.abs();
            if x.is_nan() {
                body.extend_from_slice("NaN".as_bytes());
            } else if x.is_infinite() {
                body.extend_from_slice("Inf".as_bytes());
            } else if conv == b'f' {
                let dec: u64 = if has_prec {
                    if prec > 18 { 18 } else { prec }
                } else {
                    6
                };
                push_f64_fixed(&mut body, mag, dec);
            } else if conv == b'e' || conv == b'E' {
                let dec: u64 = if has_prec { prec } else { 6 };
                exp_body(mag, dec, conv == b'E', &mut body);
            } else {
                let gp: u64 = if has_prec { prec } else { 6 };
                general_body(
                    mag,
                    gp,
                    conv == b'G',
                    if alt { NumAlt::Alt } else { NumAlt::Plain },
                    &mut body,
                );
            }
            let finite = !x.is_nan() && !x.is_infinite();
            if alt2
                && finite
                && (conv == b'f' || conv == b'e' || conv == b'E' || !alt)
                && let Some(trimmed) = apply_float_alt2(&body)?
            {
                body = trimmed;
            }
            if comma
                && finite
                && (conv == b'f' || conv == b'g' || conv == b'G')
                && let Some(grouped) = group_float_int(&body)?
            {
                body = grouped;
            }
            if neg {
                prefix.push(b'-');
            } else if plus {
                prefix.push(b'+');
            } else if space {
                prefix.push(b' ');
            }
            let pad_mode = if left {
                FieldPad::Left
            } else if mut_zero {
                FieldPad::Zero
            } else {
                FieldPad::Right
            };
            emit_field(&mut out, &prefix, &body, width, pad_mode)?;
        } else if conv == b's' || conv == b'z' {
            let mut rv = Bytes::new();
            let s: &[u8] = if matches!(v, Val::Null) {
                &b""[..]
            } else {
                until_nul(arg_text(v, buf, &mut rv))
            };
            let cut = printf_slice_end(s, if has_prec { Some(prec) } else { None }, alt2);
            let slice = &s[..cut as usize];
            let measured: u64 = if alt2 {
                utf8_noncont_count(slice)
            } else {
                slice.len() as u64
            };
            emit_field_measured(&mut out, slice, width, measured, left)?;
        } else if conv == b'c' {
            let repeat: u64 = if has_prec && prec > 1 { prec } else { 1 };
            let mut rv = Bytes::new();
            let s = until_nul(arg_text(v, buf, &mut rv));
            if s.is_empty() {
                if repeat > MAX_BUFFERED_RECORD {
                    return Err(Error::ResourceLimit);
                }
                push_repeat_byte(&mut body, 0, repeat);
            } else {
                let mut w = sqlite_utf8_step(s, 0);
                if w > 4 {
                    w = 4;
                }
                if w > MAX_BUFFERED_RECORD / repeat {
                    return Err(Error::ResourceLimit);
                }
                let ch = &s[..w as usize];
                for _ in 0..repeat {
                    body.extend_from_slice(ch);
                }
            }
            // SQLite emits the final character through the UTF-8-counted path when repeat == 1
            // or left-justified, so a lone continuation byte contributes 0 to width there.
            let is_cont = !s.is_empty() && (s[0] & 0xC0) == 0x80;
            let measured: u64 = if is_cont && (repeat == 1 || left) {
                repeat - 1
            } else {
                repeat
            };
            emit_field_measured(&mut out, &body, width, measured, left)?;
        } else if conv == b'q' || conv == b'Q' || conv == b'w' {
            if matches!(v, Val::Null) {
                let raw_null: &[u8] = if conv == b'Q' {
                    &b"NULL"[..]
                } else {
                    &b"(NULL)"[..]
                };
                let cut: u64 = if has_prec && prec < raw_null.len() as u64 {
                    prec
                } else {
                    raw_null.len() as u64
                };
                body.extend_from_slice(&raw_null[..cut as usize]);
            } else {
                let mut rv = Bytes::new();
                let s0 = until_nul(arg_text(v, buf, &mut rv));
                let cut = printf_slice_end(s0, if has_prec { Some(prec) } else { None }, alt2);
                let s = &s0[..cut as usize];
                if s.len() as u64 > (MAX_BUFFERED_RECORD - 2) / 2 {
                    return Err(Error::ResourceLimit);
                }
                let quote_char: u8 = if conv == b'w' { b'"' } else { b'\'' };
                if conv == b'Q' {
                    body.push(b'\'');
                }
                for &c in s.iter() {
                    if c == quote_char {
                        body.push(quote_char);
                    }
                    body.push(c);
                }
                if conv == b'Q' {
                    body.push(b'\'');
                }
            }
            let bview = &body;
            let measured: u64 = if alt2 {
                utf8_noncont_count(bview)
            } else {
                bview.len() as u64
            };
            emit_field_measured(&mut out, bview, width, measured, left)?;
        } else {
            break;
        }
    }
    computed(&out, true, tmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_formatting_agrees_with_the_exact_formatter() {
        let mut out = Bytes::new();
        let mut check = |x: f64| {
            for p in [0, 1, 2, 3, 6, 15, 17, 18, 40] {
                out.clear();
                push_f64_fixed(&mut out, x, p);
                assert_eq!(out, fmt_f64_fixed(x, p).as_bytes(), "{x:e} at {p}");
            }
        };
        for x in [
            0.0,
            0.5,
            2.5,
            0.125,
            1.005,
            9.5,
            0.9999999999,
            5e-324,
            f64::MIN_POSITIVE,
            f64::MAX,
            f64::INFINITY,
            f64::NAN,
            4503599627370495.5,
            4503599627370496.0,
            9007199254740991.0,
            9007199254740992.0,
        ] {
            check(x);
            check(-x);
        }
        // Around every power of two, where the shift changes.
        for e in 1..2047u64 {
            for m in [0, 1, (1 << 52) - 1, 1 << 51] {
                check(f64::from_bits(e << 52 | m));
            }
        }
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for i in 0..20_000u64 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            check(f64::from_bits(state));
            // Everyday sizes, and exact ties at each precision.
            check((state >> 24) as f64 / 1e6);
            check((state >> 40) as f64 / (1u64 << (i % 20)) as f64);
        }
    }
}
