pub mod eval;
pub mod path_ops;
pub mod tvf;
pub use eval::*;
pub use path_ops::*;
pub use tvf::*;

use crate::*;

// JSON1 parser, path engine and functions. Scalar tokens retain their exact
// source bytes so json()/json_set() round-trip number spellings, escapes and
// duplicate object keys.
#[derive(Debug)]
pub enum JKind {
    Null,
    True,
    False,
    RawNumber(Vec<u8>),
    RawString(Vec<u8>),
    Array(Vec<u64>),
    Object(Vec<JMember>),
}

#[derive(Debug)]
pub struct JMember {
    pub key_raw: Vec<u8>,
    pub key_dec: Vec<u8>,
    pub key_src: StrSpan,
    pub val: u64,
}

#[derive(Debug)]
pub struct JNode {
    pub kind: JKind,
}

#[derive(Debug)]
pub struct JDoc {
    pub nodes: Vec<JNode>,
    pub root: u64,
    pub budget_bytes: u64,
}

#[derive(Debug)]
pub struct JParse<'a> {
    pub b: &'a [u8],
    pub at: u64,
    pub doc: JDoc,
    pub depth: u64,
    pub json5: bool,
}

pub fn jp_is_line_sep(b: &[u8], at: u64) -> bool {
    at + 2 < b.len() as u64
        && b[at as usize] == 0xe2
        && b[(at + 1) as usize] == 0x80
        && (b[(at + 2) as usize] == 0xa8 || b[(at + 2) as usize] == 0xa9)
}

pub fn jp_ws5_len(b: &[u8], at: u64) -> u64 {
    let c = b[at as usize];
    if c == 0x0b || c == 0x0c {
        return 1;
    }
    if c == 0xc2 && at + 1 < b.len() as u64 && b[(at + 1) as usize] == 0xa0 {
        return 2;
    }
    if at + 2 < b.len() as u64 {
        let b1 = b[(at + 1) as usize];
        let b2 = b[(at + 2) as usize];
        if c == 0xe1 && b1 == 0x9a && b2 == 0x80 {
            return 3;
        }
        if c == 0xe2 {
            if b1 == 0x80 && ((b2 >= 0x80 && b2 <= 0x8a) || b2 == 0xa8 || b2 == 0xa9 || b2 == 0xaf)
            {
                return 3;
            }
            if b1 == 0x81 && b2 == 0x9f {
                return 3;
            }
        }
        if c == 0xe3 && b1 == 0x80 && b2 == 0x80 {
            return 3;
        }
        if c == 0xef && b1 == 0xbb && b2 == 0xbf {
            return 3;
        }
    }
    0
}

pub fn jp_skip(p: &mut JParse<'_>) -> Result<(), Error> {
    loop {
        while p.at < p.b.len() as u64 {
            let c = p.b[p.at as usize];
            if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' {
                p.at += 1;
            } else if p.json5 {
                let wl = jp_ws5_len(p.b, p.at);
                if wl != 0 {
                    p.at += wl;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        if p.json5
            && p.at + 1 < p.b.len() as u64
            && p.b[p.at as usize] == b'/'
            && p.b[(p.at + 1) as usize] == b'*'
        {
            let start = p.at;
            p.at += 2;
            let mut closed = false;
            while p.at + 1 < p.b.len() as u64 {
                if p.b[p.at as usize] == b'*' && p.b[(p.at + 1) as usize] == b'/' {
                    p.at += 2;
                    closed = true;
                    break;
                }
                p.at += 1;
            }
            if !closed {
                return Err(Error::Sql(start));
            }
            continue;
        }
        if p.json5
            && p.at + 1 < p.b.len() as u64
            && p.b[p.at as usize] == b'/'
            && p.b[(p.at + 1) as usize] == b'/'
        {
            p.at += 2;
            while p.at < p.b.len() as u64 {
                let c = p.b[p.at as usize];
                if c == b'\n' || c == b'\r' || jp_is_line_sep(p.b, p.at) {
                    break;
                }
                p.at += 1;
            }
            continue;
        }
        break;
    }
    Ok(())
}

pub fn jp_new(p: &mut JParse<'_>, kind: JKind) -> Result<u64, Error> {
    j_doc_new(&mut p.doc, kind)
}

/// First offset in `b[from..n]` where `b[i]` is `< 0x20`, `'"'`, `'\\'`, or `q`, or `n` if none.
pub fn j_find_str_stop(b: &[u8], from: u64, n: u64, q: u8) -> u64 {
    let mut i = from;
    if i < n && n.wrapping_sub(i) >= 32 {
        let v_sp = U8x32::splat(0x20);
        let v_qt = U8x32::splat(34);
        let v_bs = U8x32::splat(92);
        let v_q = U8x32::splat(q);
        let lim: u64 = n.wrapping_sub(32);
        while i <= lim {
            let v = U8x32::load(b, i);
            let m = ((v.lt_lanes(v_sp) | v.eq_lanes(v_qt)) | (v.eq_lanes(v_bs) | v.eq_lanes(v_q)))
                .bitmask();
            if m != 0 {
                return i.wrapping_add((m as u64).trailing_zeros() as u64);
            }
            i = i.wrapping_add(32);
        }
        if i < n {
            let v = U8x32::load(b, lim);
            let skip = i.wrapping_sub(lim) as u32;
            let m: u32 = ((v.lt_lanes(v_sp) | v.eq_lanes(v_qt))
                | (v.eq_lanes(v_bs) | v.eq_lanes(v_q)))
            .bitmask()
                & 0xffff_ffffu32.wrapping_shl(skip);
            if m != 0 {
                return lim.wrapping_add((m as u64).trailing_zeros() as u64);
            }
        }
        return n;
    }
    while i < n {
        let c = b[i as usize];
        if c < 0x20 || c == 34 || c == 92 || c == q {
            return i;
        }
        i = i.wrapping_add(1);
    }
    n
}

pub fn jp_scan_string(p: &mut JParse<'_>) -> Result<Vec<u8>, Error> {
    jp_scan_string_mode(p, false)
}

pub fn jp_scan_string_mode(p: &mut JParse<'_>, allow_other_escape: bool) -> Result<Vec<u8>, Error> {
    let start = p.at;
    if p.at >= p.b.len() as u64 {
        return Err(Error::Sql(start));
    }
    let q = p.b[p.at as usize];
    if q != b'"' && !(p.json5 && q == b'\'') {
        return Err(Error::Sql(start));
    }
    p.at += 1;
    let body_start = p.at;
    let first = j_find_str_stop(p.b, body_start, p.b.len() as u64, q);
    if first >= p.b.len() as u64 {
        return Err(Error::Sql(start));
    }
    if p.b[first as usize] == q {
        let mut out = Bytes::with_capacity((first - body_start + 2) as usize);
        out.push_byte(b'"');
        if first > body_start {
            out.push_bytes(&p.b[body_start as usize..first as usize]);
        }
        out.push_byte(b'"');
        p.at = first + 1;
        return Ok(out);
    }
    let mut out = Bytes::with_capacity((first - body_start + 16) as usize);
    out.push_byte(b'"');
    if first > body_start {
        out.push_bytes(&p.b[body_start as usize..first as usize]);
    }
    p.at = first;
    let mut prev_hi = false;
    while p.at < p.b.len() as u64 {
        let was_hi = prev_hi;
        prev_hi = false;
        let c = p.b[p.at as usize];
        if c == q {
            p.at += 1;
            out.push_byte(b'"');
            return Ok(out);
        }
        if c == b'\n' || c == b'\r' {
            if !p.json5 {
                return Err(Error::Sql(p.at));
            }
            if c == b'\n' {
                out.push_bytes("\\n".as_bytes());
            } else {
                out.push_bytes("\\r".as_bytes());
            }
            p.at += 1;
            continue;
        }
        if c == b'\\' {
            p.at += 1;
            if p.at >= p.b.len() as u64 {
                return Err(Error::Sql(p.at));
            }
            let e = p.b[p.at as usize];
            if e == b'x' {
                if !p.json5 {
                    return Err(Error::Sql(p.at));
                }
                if p.at + 2 >= p.b.len() as u64
                    || hex_digit(p.b[(p.at + 1) as usize]) < 0
                    || hex_digit(p.b[(p.at + 2) as usize]) < 0
                {
                    return Err(Error::Sql(p.at));
                }
                out.push_bytes("\\u00".as_bytes());
                out.push_byte(p.b[(p.at + 1) as usize]);
                out.push_byte(p.b[(p.at + 2) as usize]);
                p.at += 3;
            } else if e == b'u' {
                if p.at + 4 >= p.b.len() as u64 {
                    return Err(Error::Sql(p.at));
                }
                let mut cp: u32 = 0;
                for k in 1u64..5 {
                    let d = hex_digit(p.b[(p.at + k) as usize]);
                    if d < 0 {
                        return Err(Error::Sql(p.at + k));
                    }
                    cp = (cp << 4) | d as u32;
                }
                out.push_bytes("\\u".as_bytes());
                out.push_bytes(&p.b[(p.at + 1) as usize..(p.at + 5) as usize]);
                prev_hi = cp >= 0xd800 && cp <= 0xdbff;
                p.at += 5;
            } else if e == b'v' && p.json5 {
                out.push_bytes("\\u000b".as_bytes());
                p.at += 1;
            } else if e == b'0' && p.json5 {
                if p.at + 1 < p.b.len() as u64 && is_digit(p.b[(p.at + 1) as usize]) {
                    return Err(Error::Sql(p.at));
                }
                out.push_bytes("\\u0000".as_bytes());
                p.at += 1;
            } else if (e == b'\n' || e == b'\r') && p.json5 {
                // Keep a continuation break after a high surrogate so decoding never pairs across it.
                if was_hi {
                    out.push_byte(b'\\');
                    out.push_byte(b'\n');
                }
                p.at += 1;
                if e == b'\r' && p.at < p.b.len() as u64 && p.b[p.at as usize] == b'\n' {
                    p.at += 1;
                }
            } else if p.json5
                && e == 0xe2
                && p.at + 3 <= p.b.len() as u64
                && p.b[(p.at + 1) as usize] == 0x80
                && (p.b[(p.at + 2) as usize] == 0xa8 || p.b[(p.at + 2) as usize] == 0xa9)
            {
                if was_hi {
                    out.push_byte(b'\\');
                    out.push_byte(b'\n');
                }
                p.at += 3;
            } else if e == b'b' || e == b'f' || e == b'n' || e == b'r' || e == b't' {
                out.push_byte(b'\\');
                out.push_byte(e);
                p.at += 1;
            } else if e == b'"' {
                out.push_bytes("\\\"".as_bytes());
                p.at += 1;
            } else if e == b'\\' {
                out.push_bytes("\\\\".as_bytes());
                p.at += 1;
            } else if e == b'/' {
                out.push_bytes("\\/".as_bytes());
                p.at += 1;
            } else if e == b'\'' && p.json5 {
                out.push_byte(b'\'');
                p.at += 1;
            } else if allow_other_escape {
                out.push_byte(b'\\');
                out.push_byte(e);
                p.at += 1;
            } else {
                return Err(Error::Sql(p.at));
            }
        } else if c < 0x20 {
            if !p.json5 {
                return Err(Error::Sql(p.at));
            }
            out.push_bytes("\\u00".as_bytes());
            heme_rt::bytes_::push_hex(&mut out, c as u64, 2, heme_rt::Case::Lower);
            p.at += 1;
        } else if c == b'"' {
            out.push_bytes("\\\"".as_bytes());
            p.at += 1;
        } else {
            let next = j_find_str_stop(p.b, p.at + 1, p.b.len() as u64, q);
            out.push_bytes(&p.b[p.at as usize..next as usize]);
            p.at = next;
        }
    }
    Err(Error::Sql(start))
}

pub fn j_utf8_push(out: &mut Bytes, cp: u32, keep_surrogates: bool) {
    if keep_surrogates && cp >= 0xd800 && cp <= 0xdfff {
        // Preserve lone UTF-16 surrogates as three-byte WTF-8 sequences for key matching.
        out.push_byte((0xe0 | (cp >> 12)) as u8);
        out.push_byte((0x80 | ((cp >> 6) & 0x3f)) as u8);
        out.push_byte((0x80 | (cp & 0x3f)) as u8);
    } else {
        let _ = push_scalar(out, cp);
    }
}

pub fn j_decode_string(raw: &[u8], keep_surrogates: bool) -> Vec<u8> {
    let mut out = Bytes::new();
    if raw.len() < 2 {
        return Vec::new();
    }
    let b = raw;
    let mut i: u64 = 1;
    let end: u64 = raw.len() as u64 - 1;
    while i < end {
        let c = b[i as usize];
        if c != b'\\' {
            out.push_byte(c);
            i += 1;
        } else {
            i += 1;
            let e: u8 = if i < end { b[i as usize] } else { 0 };
            i += 1;
            if e == b'"' {
                out.push_byte(b'"');
            } else if e == b'\\' {
                out.push_byte(b'\\');
            } else if e == b'/' {
                out.push_byte(b'/');
            } else if e == b'b' {
                out.push_byte(8);
            } else if e == b'f' {
                out.push_byte(12);
            } else if e == b'n' {
                out.push_byte(10);
            } else if e == b'r' {
                out.push_byte(13);
            } else if e == b't' {
                out.push_byte(9);
            } else if e == b'\n' {
            } else if e == b'\r' {
                if i < end && b[i as usize] == b'\n' {
                    i += 1;
                }
            } else if e == 0xe2
                && i + 2 <= end
                && b[i as usize] == 0x80
                && (b[(i + 1) as usize] == 0xa8 || b[(i + 1) as usize] == 0xa9)
            {
                i += 2;
            } else if e == b'x' {
                let mut mut_cp: u32 = 0;
                for _k in 0u64..2 {
                    let d: i64 = if i < end {
                        hex_digit(b[i as usize])
                    } else {
                        -1
                    };
                    mut_cp = (mut_cp << 4) | (if d < 0 { 0 } else { d as u32 });
                    i += 1;
                }
                j_utf8_push(&mut out, mut_cp, keep_surrogates);
            } else if e == b'u' {
                let mut mut_cp: u32 = 0;
                for k in 0u64..4 {
                    let d = hex_digit(b[(i + k) as usize]);
                    mut_cp = (mut_cp << 4) | (if d < 0 { 0 } else { d as u32 });
                }
                i += 4;
                if mut_cp >= 0xd800
                    && mut_cp <= 0xdbff
                    && i + 5 < end
                    && b[i as usize] == b'\\'
                    && b[(i + 1) as usize] == b'u'
                {
                    let mut mut_lo: u32 = 0;
                    for k in 0u64..4 {
                        let d = hex_digit(b[(i + 2 + k) as usize]);
                        mut_lo = (mut_lo << 4) | (if d < 0 { 0 } else { d as u32 });
                    }
                    if mut_lo >= 0xdc00 && mut_lo <= 0xdfff {
                        let full: u32 = 0x10000 + ((mut_cp - 0xd800) << 10) + (mut_lo - 0xdc00);
                        j_utf8_push(&mut out, full, keep_surrogates);
                        i += 6;
                    } else {
                        j_utf8_push(&mut out, mut_cp, keep_surrogates);
                    }
                } else {
                    j_utf8_push(&mut out, mut_cp, keep_surrogates);
                }
            } else {
                out.push_byte(e);
            }
        }
    }
    out
}

pub fn j_match_ascii_ci(b: &[u8], at: u64, kw: &[u8]) -> bool {
    if at > b.len() as u64 || kw.len() as u64 > b.len() as u64 - at {
        return false;
    }
    for k in 0..kw.len() as u64 {
        let c = b[(at + k) as usize];
        let lc: u8 = if c >= b'A' && c <= b'Z' { c + 32 } else { c };
        if lc != kw[k as usize] {
            return false;
        }
    }
    true
}

pub fn jp_number5(p: &mut JParse<'_>) -> Result<u64, Error> {
    let start = p.at;
    let mut neg = false;
    if p.at < p.b.len() as u64 && (p.b[p.at as usize] == b'+' || p.b[p.at as usize] == b'-') {
        neg = p.b[p.at as usize] == b'-';
        p.at += 1;
    }
    let inf_len: u64 = if j_match_ascii_ci(p.b, p.at, b"infinity") {
        8
    } else if j_match_ascii_ci(p.b, p.at, b"inf") {
        3
    } else {
        0
    };
    if inf_len > 0 {
        p.at += inf_len;
        let mut raw: Vec<u8> = Vec::new();
        if neg {
            raw.extend_from_slice(b"-9e999");
        } else {
            raw.extend_from_slice(b"9e999");
        }
        return jp_new(p, JKind::RawNumber(raw));
    }
    if p.at + 3 <= p.b.len() as u64 && &p.b[p.at as usize..(p.at + 3) as usize] == b"NaN" {
        p.at += 3;
        return jp_new(p, JKind::Null);
    }
    if p.at + 1 < p.b.len() as u64
        && p.b[p.at as usize] == b'0'
        && (p.b[(p.at + 1) as usize] == b'x' || p.b[(p.at + 1) as usize] == b'X')
    {
        p.at += 2;
        let hs = p.at;
        let mut val: u64 = 0;
        let mut over = false;
        while p.at < p.b.len() as u64 && hex_digit(p.b[p.at as usize]) >= 0 {
            let d = hex_digit(p.b[p.at as usize]) as u64;
            if !over {
                if val > (u64::MAX - d) / 16 {
                    over = true;
                } else {
                    val = val * 16 + d;
                }
            }
            p.at += 1;
        }
        if p.at == hs {
            return Err(Error::Sql(start));
        }
        let mut out = Bytes::new();
        if neg {
            out.push_byte(b'-');
        }
        if over {
            out.push_bytes("9.0e999".as_bytes());
        } else {
            push_u64_text(&mut out, val);
        }
        return jp_new(p, JKind::RawNumber(out));
    }
    let num_start = p.at;
    let mut int_digits: u64 = 0;
    while p.at < p.b.len() as u64 && is_digit(p.b[p.at as usize]) {
        int_digits += 1;
        p.at += 1;
    }
    if int_digits > 1 && p.b[num_start as usize] == b'0' {
        return Err(Error::Sql(num_start));
    }
    let mut mut_frac_digits: u64 = 0;
    if p.at < p.b.len() as u64 && p.b[p.at as usize] == b'.' {
        p.at += 1;
        while p.at < p.b.len() as u64 && is_digit(p.b[p.at as usize]) {
            mut_frac_digits += 1;
            p.at += 1;
        }
    }
    if int_digits == 0 && mut_frac_digits == 0 {
        return Err(Error::Sql(start));
    }
    if p.at < p.b.len() as u64 && (p.b[p.at as usize] == b'e' || p.b[p.at as usize] == b'E') {
        p.at += 1;
        if p.at < p.b.len() as u64 && (p.b[p.at as usize] == b'+' || p.b[p.at as usize] == b'-') {
            p.at += 1;
        }
        let es = p.at;
        while p.at < p.b.len() as u64 && is_digit(p.b[p.at as usize]) {
            p.at += 1;
        }
        if p.at == es {
            return Err(Error::Sql(p.at));
        }
    }
    let num_end = p.at;
    let mut out = Bytes::new();
    if neg {
        out.push_byte(b'-');
    }
    if num_start < num_end && p.b[num_start as usize] == b'.' {
        out.push_byte(b'0');
    }
    let mut mut_seen_dot = false;
    let mut mut_frac_seen = false;
    let mut mut_exp_seen = false;
    let mut j = num_start;
    while j < num_end {
        let c = p.b[j as usize];
        if c == b'e' || c == b'E' {
            if mut_seen_dot && !mut_frac_seen {
                out.push_byte(b'0');
            }
            mut_exp_seen = true;
            out.push_bytes(&p.b[j as usize..num_end as usize]);
            break;
        }
        if c == b'.' {
            mut_seen_dot = true;
            mut_frac_seen = false;
            out.push_byte(b'.');
            j += 1;
            continue;
        }
        if mut_seen_dot {
            mut_frac_seen = true;
        }
        out.push_byte(c);
        j += 1;
    }
    if mut_seen_dot && !mut_frac_seen && !mut_exp_seen {
        out.push_byte(b'0');
    }
    jp_new(p, JKind::RawNumber(out))
}

pub fn j5_id_start(c: u8) -> bool {
    (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z') || c == b'_' || c == b'$' || c >= 0x80
}

pub fn j5_id_cont(c: u8) -> bool {
    j5_id_start(c) || (c >= b'0' && c <= b'9')
}

pub fn jp_parse_value(p: &mut JParse<'_>) -> Result<u64, Error> {
    if p.depth >= 256 {
        return Err(Error::ResourceLimit);
    }
    p.depth += 1;
    jp_skip(p)?;
    if p.at >= p.b.len() as u64 {
        return Err(Error::Sql(p.at));
    }
    let c = p.b[p.at as usize];
    let id: u64;
    if c == b'{' {
        let mut members: Vec<JMember> = Vec::new();
        let holder: u64 = jp_new(p, JKind::Object(Vec::new()))?;
        p.at += 1;
        jp_skip(p)?;
        if p.at < p.b.len() as u64 && p.b[p.at as usize] == b'}' {
            p.at += 1;
            p.depth -= 1;
            return Ok(holder);
        }
        loop {
            jp_skip(p)?;
            if p.json5 && p.at < p.b.len() as u64 && p.b[p.at as usize] == b'}' {
                p.at += 1;
                break;
            }
            let mut kr: Vec<u8> = Vec::new();
            let mut kd: Vec<u8> = Vec::new();
            let mut key_src = StrSpan { off: 0, len: 0 };
            if p.json5
                && p.at < p.b.len() as u64
                && p.b[p.at as usize] != b'"'
                && p.b[p.at as usize] != b'\''
            {
                let ks = p.at;
                let mut has_esc = false;
                while p.at < p.b.len() as u64 {
                    let c = p.b[p.at as usize];
                    if c == b'\\' {
                        if p.at + 5 >= p.b.len() as u64 || p.b[(p.at + 1) as usize] != b'u' {
                            return Err(Error::Sql(p.at));
                        }
                        for k in 2u64..6 {
                            if hex_digit(p.b[(p.at + k) as usize]) < 0 {
                                return Err(Error::Sql(p.at + k));
                            }
                        }
                        has_esc = true;
                        p.at += 6;
                    } else if c >= 0x80 && jp_ws5_len(p.b, p.at) != 0 {
                        break;
                    } else if if p.at == ks {
                        j5_id_start(c)
                    } else {
                        j5_id_cont(c)
                    } {
                        p.at += 1;
                    } else {
                        break;
                    }
                }
                if p.at == ks {
                    return Err(Error::Sql(p.at));
                }
                if p.at > u32::MAX as u64 {
                    return Err(Error::ResourceLimit);
                }
                let raw_tok = &p.b[ks as usize..p.at as usize];
                key_src = StrSpan {
                    off: ks as u32,
                    len: raw_tok.len() as u64 as u32,
                };
                if has_esc {
                    let mut quoted = Bytes::with_capacity(raw_tok.len() + 2);
                    quoted.push_byte(b'"');
                    quoted.push_bytes(raw_tok);
                    quoted.push_byte(b'"');
                    let dec = j_decode_string(&quoted, true);
                    kr.extend_from_slice(&quoted);
                    kd.extend_from_slice(&dec);
                } else {
                    let mut enc = Bytes::new();
                    j_encode_bounded(raw_tok, &mut enc)?;
                    kr.extend_from_slice(&enc);
                    kd.extend_from_slice(raw_tok);
                }
            } else {
                let ks = p.at;
                let raw = jp_scan_string(p)?;
                if p.at > u32::MAX as u64 {
                    return Err(Error::ResourceLimit);
                }
                if p.at >= ks + 2 {
                    key_src = StrSpan {
                        off: (ks + 1) as u32,
                        len: (p.at - ks - 2) as u32,
                    };
                }
                kr.extend_from_slice(&raw);
                let dec = j_decode_string(&raw, true);
                kd.extend_from_slice(&dec);
            }
            jp_skip(p)?;
            if p.at >= p.b.len() as u64 || p.b[p.at as usize] != b':' {
                return Err(Error::Sql(p.at));
            }
            p.at += 1;
            let child: u64 = jp_parse_value(p)?;
            j_charge(
                &mut p.doc,
                j_cap_add(J_MEMBER_BYTES, j_cap_add(kr.len() as u64, kd.len() as u64)),
            )?;
            members.push(JMember {
                key_raw: kr,
                key_dec: kd,
                key_src,
                val: child,
            });
            jp_skip(p)?;
            if p.at >= p.b.len() as u64 {
                return Err(Error::Sql(p.at));
            }
            if p.b[p.at as usize] == b',' {
                p.at += 1;
                continue;
            }
            if p.b[p.at as usize] == b'}' {
                p.at += 1;
                break;
            }
            return Err(Error::Sql(p.at));
        }
        p.doc.nodes[holder as usize].kind = JKind::Object(members);
        id = holder;
    } else if c == b'[' {
        let mut items: Vec<u64> = Vec::new();
        let holder: u64 = jp_new(p, JKind::Array(Vec::new()))?;
        p.at += 1;
        jp_skip(p)?;
        if p.at < p.b.len() as u64 && p.b[p.at as usize] == b']' {
            p.at += 1;
            p.depth -= 1;
            return Ok(holder);
        }
        loop {
            let child: u64 = jp_parse_value(p)?;
            j_charge(&mut p.doc, J_ITEM_BYTES)?;
            items.push(child);
            jp_skip(p)?;
            if p.at >= p.b.len() as u64 {
                return Err(Error::Sql(p.at));
            }
            if p.b[p.at as usize] == b',' {
                p.at += 1;
                if p.json5 {
                    jp_skip(p)?;
                    if p.at < p.b.len() as u64 && p.b[p.at as usize] == b']' {
                        p.at += 1;
                        break;
                    }
                }
                continue;
            }
            if p.b[p.at as usize] == b']' {
                p.at += 1;
                break;
            }
            return Err(Error::Sql(p.at));
        }
        p.doc.nodes[holder as usize].kind = JKind::Array(items);
        id = holder;
    } else if c == b'"' || (p.json5 && c == b'\'') {
        let raw = jp_scan_string(p)?;
        id = jp_new(p, JKind::RawString(raw))?;
    } else if c == b't' {
        if p.at + 4 <= p.b.len() as u64 && &p.b[p.at as usize..(p.at + 4) as usize] == b"true" {
            p.at += 4;
            id = jp_new(p, JKind::True)?;
        } else {
            return Err(Error::Sql(p.at));
        }
    } else if c == b'f' {
        if p.at + 5 <= p.b.len() as u64 && &p.b[p.at as usize..(p.at + 5) as usize] == b"false" {
            p.at += 5;
            id = jp_new(p, JKind::False)?;
        } else {
            return Err(Error::Sql(p.at));
        }
    } else if c == b'n' {
        if p.at + 4 <= p.b.len() as u64 && &p.b[p.at as usize..(p.at + 4) as usize] == b"null" {
            p.at += 4;
            id = jp_new(p, JKind::Null)?;
        } else {
            return Err(Error::Sql(p.at));
        }
    } else if p.json5
        && (c == b'-'
            || c == b'+'
            || c == b'.'
            || is_digit(c)
            || c == b'I'
            || c == b'i'
            || c == b'N')
    {
        id = jp_number5(p)?;
    } else if c == b'-' || is_digit(c) {
        let start = p.at;
        if p.b[p.at as usize] == b'-' {
            p.at += 1;
        }
        if p.at >= p.b.len() as u64 || !is_digit(p.b[p.at as usize]) {
            return Err(Error::Sql(p.at));
        }
        if p.b[p.at as usize] == b'0' {
            p.at += 1;
            if p.at < p.b.len() as u64 && is_digit(p.b[p.at as usize]) {
                return Err(Error::Sql(p.at));
            }
        } else {
            while p.at < p.b.len() as u64 && is_digit(p.b[p.at as usize]) {
                p.at += 1;
            }
        }
        if p.at < p.b.len() as u64 && p.b[p.at as usize] == b'.' {
            p.at += 1;
            let fs = p.at;
            while p.at < p.b.len() as u64 && is_digit(p.b[p.at as usize]) {
                p.at += 1;
            }
            if p.at == fs {
                return Err(Error::Sql(p.at));
            }
        }
        if p.at < p.b.len() as u64 && (p.b[p.at as usize] == b'e' || p.b[p.at as usize] == b'E') {
            p.at += 1;
            if p.at < p.b.len() as u64 && (p.b[p.at as usize] == b'+' || p.b[p.at as usize] == b'-')
            {
                p.at += 1;
            }
            let es = p.at;
            while p.at < p.b.len() as u64 && is_digit(p.b[p.at as usize]) {
                p.at += 1;
            }
            if p.at == es {
                return Err(Error::Sql(p.at));
            }
        }
        let mut raw: Vec<u8> = Vec::new();
        raw.extend_from_slice(&p.b[start as usize..p.at as usize]);
        id = jp_new(p, JKind::RawNumber(raw))?;
    } else {
        return Err(Error::Sql(p.at));
    }
    p.depth -= 1;
    Ok(id)
}

pub fn j_parse_mode(src: &[u8], json5: bool) -> Result<JDoc, Error> {
    let mut p = JParse {
        b: src,
        at: 0,
        doc: JDoc {
            nodes: Vec::new(),
            root: 0,
            budget_bytes: 0,
        },
        depth: 0,
        json5,
    };
    let root: u64 = jp_parse_value(&mut p)?;
    jp_skip(&mut p)?;
    if p.at != src.len() as u64 {
        return Err(Error::Sql(p.at));
    }
    let mut doc = p.doc;
    doc.root = root;
    Ok(doc)
}

pub fn j_parse(src: &[u8]) -> Result<JDoc, Error> {
    j_parse_mode(src, true)
}

pub fn j_parse_strict(src: &[u8]) -> Result<JDoc, Error> {
    j_parse_mode(src, false)
}

pub fn j_out_byte(out: &mut Bytes, c: u8) -> Result<(), Error> {
    if out.len() as u64 >= MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    out.push_byte(c);
    Ok(())
}

pub fn j_out_str(out: &mut Bytes, bytes: &str) -> Result<(), Error> {
    if bytes.len() as u64 > MAX_BUFFERED_RECORD
        || out.len() as u64 > MAX_BUFFERED_RECORD - bytes.len() as u64
    {
        return Err(Error::ResourceLimit);
    }
    out.push_bytes(bytes.as_bytes());
    Ok(())
}

pub fn j_write(doc: &JDoc, id: u64, out: &mut Bytes) -> Result<(), Error> {
    j_write_at(doc, id, 0, out)
}

pub fn j_write_raw_string(out: &mut Bytes, b: &[u8]) -> Result<(), Error> {
    if find_byte(b, 0, b.len() as u64, b'\n') == b.len() as u64 {
        push_bounded(out, b)?;
        return Ok(());
    }
    let mut seg: u64 = 0;
    let mut i: u64 = 0;
    while i < b.len() as u64 {
        if b[i as usize] == b'\\' && i + 1 < b.len() as u64 {
            if b[(i + 1) as usize] == b'\n' {
                if i > seg {
                    push_bounded(out, &b[seg as usize..i as usize])?;
                }
                i += 2;
                seg = i;
                continue;
            }
            i += 2;
            continue;
        }
        i += 1;
    }
    if seg < b.len() as u64 {
        push_bounded(out, &b[seg as usize..b.len()])?;
    };
    Ok(())
}

pub fn j_write_at(doc: &JDoc, id: u64, depth: u64, out: &mut Bytes) -> Result<(), Error> {
    if depth >= 256 {
        return Err(Error::ResourceLimit);
    }
    if id >= doc.nodes.len() as u64 {
        return Err(Error::Corrupt);
    }
    match &doc.nodes[id as usize].kind {
        JKind::Null => j_out_str(out, "null"),
        JKind::True => j_out_str(out, "true"),
        JKind::False => j_out_str(out, "false"),
        JKind::RawNumber(b) => push_bounded(out, b),
        JKind::RawString(b) => j_write_raw_string(out, b),
        JKind::Array(items) => {
            j_out_byte(out, b'[')?;
            for i in 0..items.len() as u64 {
                if i > 0 {
                    j_out_byte(out, b',')?;
                }
                j_write_at(doc, items[i as usize], depth + 1, out)?;
            }
            j_out_byte(out, b']')
        }
        JKind::Object(members) => {
            j_out_byte(out, b'{')?;
            for i in 0..members.len() as u64 {
                if i > 0 {
                    j_out_byte(out, b',')?;
                }
                j_write_raw_string(out, &members[i as usize].key_raw)?;
                j_out_byte(out, b':')?;
                j_write_at(doc, members[i as usize].val, depth + 1, out)?;
            }
            j_out_byte(out, b'}')
        }
    }
}

pub fn j_serialize(doc: &JDoc) -> Result<Bytes, Error> {
    let mut out = Bytes::new();
    j_write(doc, doc.root, &mut out)?;
    Ok(out)
}

pub fn j_clone_node(dest: &mut JDoc, src: &JDoc, id: u64) -> Result<u64, Error> {
    j_clone_node_at(dest, src, id, 0)
}

pub fn j_clone_node_at(dest: &mut JDoc, src: &JDoc, id: u64, depth: u64) -> Result<u64, Error> {
    if depth >= 256 {
        return Err(Error::ResourceLimit);
    }
    if id >= src.nodes.len() as u64 {
        return Err(Error::Corrupt);
    }
    match &src.nodes[id as usize].kind {
        JKind::Null => j_doc_new(dest, JKind::Null),
        JKind::True => j_doc_new(dest, JKind::True),
        JKind::False => j_doc_new(dest, JKind::False),
        JKind::RawNumber(b) => j_doc_new(dest, JKind::RawNumber(b.clone())),
        JKind::RawString(b) => j_doc_new(dest, JKind::RawString(b.clone())),
        JKind::Array(items) => {
            let mut out: Vec<u64> = Vec::new();
            for &item in items.iter() {
                let cid: u64 = j_clone_node_at(dest, src, item, depth + 1)?;
                out.push(cid);
            }
            j_doc_new(dest, JKind::Array(out))
        }
        JKind::Object(members) => {
            let mut out: Vec<JMember> = Vec::new();
            for m in members.iter() {
                let cid: u64 = j_clone_node_at(dest, src, m.val, depth + 1)?;
                out.push(JMember {
                    key_raw: m.key_raw.clone(),
                    key_dec: m.key_dec.clone(),
                    val: cid,
                    key_src: StrSpan { off: 0, len: 0 },
                });
            }
            j_doc_new(dest, JKind::Object(out))
        }
    }
}

pub fn j_patch_merge(
    base: &mut JDoc,
    base_id: u64,
    patch: &JDoc,
    patch_id: u64,
) -> Result<u64, Error> {
    j_patch_merge_at(base, base_id, patch, patch_id, 0)
}

pub fn j_patch_merge_at(
    base: &mut JDoc,
    base_id: u64,
    patch: &JDoc,
    patch_id: u64,
    depth: u64,
) -> Result<u64, Error> {
    if depth >= 256 {
        return Err(Error::ResourceLimit);
    }
    let pkind = &patch.nodes[patch_id as usize].kind;
    let JKind::Object(pmembers0) = pkind else {
        return j_clone_node(base, patch, patch_id);
    };
    // Swap out the object's member list in place (matching j_modify_at; sole caller drops base on error).
    let mut members = match std::mem::replace(&mut base.nodes[base_id as usize].kind, JKind::Null) {
        JKind::Object(m) => m,
        _ => Vec::new(),
    };
    for pm in pmembers0.iter() {
        let mut hit: Option<u64> = None;
        for i in 0..members.len() as u64 {
            if members[i as usize].key_dec == pm.key_dec {
                hit = Some(i);
                break;
            }
        }
        let pval_kind = &patch.nodes[pm.val as usize].kind;
        if matches!(pval_kind, JKind::Null) {
            if let Some(hi) = hit {
                let _ = remove_at(&mut members, hi).unwrap_or_else(|_| JMember {
                    key_raw: Vec::new(),
                    key_dec: Vec::new(),
                    val: 0,
                    key_src: StrSpan { off: 0, len: 0 },
                });
            }
            continue;
        }
        let new_val: u64 = if matches!(pval_kind, JKind::Object(_)) {
            let obj: u64 = if let Some(hi) = hit
                && matches!(
                    base.nodes[members[hi as usize].val as usize].kind,
                    JKind::Object(_)
                ) {
                members[hi as usize].val
            } else {
                j_doc_new(base, JKind::Object(Vec::new()))?
            };
            j_patch_merge_at(base, obj, patch, pm.val, depth + 1)?
        } else {
            j_clone_node(base, patch, pm.val)?
        };
        if let Some(hi) = hit {
            members[hi as usize].val = new_val;
        } else {
            j_charge(
                base,
                j_cap_add(
                    J_MEMBER_BYTES,
                    j_cap_add(pm.key_raw.len() as u64, pm.key_dec.len() as u64),
                ),
            )?;
            members.push(JMember {
                key_raw: pm.key_raw.clone(),
                key_dec: pm.key_dec.clone(),
                val: new_val,
                key_src: StrSpan { off: 0, len: 0 },
            });
        }
    }
    base.nodes[base_id as usize].kind = JKind::Object(members);
    Ok(base_id)
}

pub fn j_patch_root(base: &mut JDoc, patch: &JDoc) -> Result<u64, Error> {
    let pkind = &patch.nodes[patch.root as usize].kind;
    if matches!(pkind, JKind::Object(_)) {
        let obj: u64 = if matches!(base.nodes[base.root as usize].kind, JKind::Object(_)) {
            base.root
        } else {
            j_doc_new(base, JKind::Object(Vec::new()))?
        };
        return j_patch_merge(base, obj, patch, patch.root);
    }
    j_clone_node(base, patch, patch.root)
}

#[derive(Debug)]
pub enum JStep {
    Key(Vec<u8>, Option<Vec<u8>>),
    Index(u64),
    End,
    FromEnd(u64),
}

pub fn j_scan_path_string(s: &[u8], at: u64) -> Result<(u64, u64), Error> {
    if at >= s.len() as u64 || s[at as usize] != b'"' {
        return Err(Error::Sql(0));
    }
    let mut i: u64 = at + 1;
    while i < s.len() as u64 {
        let c = s[i as usize];
        if c == b'"' {
            return Ok((at, i + 1));
        }
        if c < 0x20 {
            return Err(Error::Sql(0));
        }
        if c == b'\\' {
            i += 1;
            if i >= s.len() as u64 {
                return Err(Error::Sql(0));
            }
            if s[i as usize] == b'u' {
                if i + 4 >= s.len() as u64 {
                    return Err(Error::Sql(0));
                }
                for k in 1u64..5 {
                    if hex_digit(s[(i + k) as usize]) < 0 {
                        return Err(Error::Sql(0));
                    }
                }
                i += 5;
            } else if s[i as usize] == b'x' {
                if i + 2 >= s.len() as u64 {
                    return Err(Error::Sql(0));
                }
                for k in 1u64..3 {
                    if hex_digit(s[(i + k) as usize]) < 0 {
                        return Err(Error::Sql(0));
                    }
                }
                i += 3;
            } else if s[i as usize] == b'\r'
                && i + 1 < s.len() as u64
                && s[(i + 1) as usize] == b'\n'
            {
                i += 2;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    Err(Error::Sql(0))
}

pub fn j_parse_path_key(s: &[u8], at: u64) -> Result<(JStep, u64), Error> {
    let (a, b) = j_scan_path_string(s, at)?;
    let mut sp = JParse {
        b: &s[a as usize..b as usize],
        at: 0,
        doc: JDoc {
            nodes: Vec::new(),
            root: 0,
            budget_bytes: 0,
        },
        depth: 0,
        json5: true,
    };
    let raw = jp_scan_string_mode(&mut sp, true)?;
    let dec = j_decode_string(&s[a as usize..b as usize], true);
    Ok((JStep::Key(dec, Some(raw)), b))
}

pub fn j_parse_path(s0: &[u8]) -> Result<Vec<JStep>, Error> {
    let s = until_nul(s0);
    if s.is_empty() || s[0] != b'$' {
        return Err(Error::Sql(0));
    }
    let mut steps: Vec<JStep> = Vec::new();
    let mut i: u64 = 1;
    while i < s.len() as u64 {
        if steps.len() >= 256 {
            return Err(Error::Sql(0));
        }
        let c = s[i as usize];
        if c == b'.' {
            i += 1;
            if i >= s.len() as u64 {
                return Err(Error::Sql(0));
            }
            if s[i as usize] == b'"' {
                let (step, next) = j_parse_path_key(s, i)?;
                steps.push(step);
                i = next;
            } else {
                let start = i;
                while i < s.len() as u64 && s[i as usize] != b'.' && s[i as usize] != b'[' {
                    i += 1;
                }
                if i == start {
                    return Err(Error::Sql(0));
                }
                let mut key: Vec<u8> = Vec::new();
                key.extend_from_slice(&s[start as usize..i as usize]);
                steps.push(JStep::Key(key, None));
            }
        } else if c == b'[' {
            i += 1;
            if i >= s.len() as u64 {
                return Err(Error::Sql(0));
            }
            if s[i as usize] == b'"' {
                let (step, next) = j_parse_path_key(s, i)?;
                steps.push(step);
                i = next;
                if i >= s.len() as u64 || s[i as usize] != b']' {
                    return Err(Error::Sql(0));
                }
                i += 1;
                continue;
            }
            if s[i as usize] == b'#' {
                i += 1;
                if i < s.len() as u64 && s[i as usize] == b'-' {
                    i += 1;
                    let start = i;
                    let mut n: u64 = 0;
                    let mut over = false;
                    while i < s.len() as u64 && is_digit(s[i as usize]) {
                        if !over {
                            let d = (s[i as usize] - b'0') as u64;
                            if n > (MAX_BUFFERED_RECORD - d) / 10 {
                                over = true;
                                n = MAX_BUFFERED_RECORD + 1;
                            } else {
                                n = n * 10 + d;
                            }
                        }
                        i += 1;
                    }
                    if i == start {
                        return Err(Error::Sql(0));
                    }
                    if i >= s.len() as u64 || s[i as usize] != b']' {
                        return Err(Error::Sql(0));
                    }
                    i += 1;
                    steps.push(JStep::FromEnd(n));
                } else {
                    if i >= s.len() as u64 || s[i as usize] != b']' {
                        return Err(Error::Sql(0));
                    }
                    i += 1;
                    steps.push(JStep::End);
                }
                continue;
            }
            let start = i;
            let mut n: u64 = 0;
            let mut over = false;
            while i < s.len() as u64 && is_digit(s[i as usize]) {
                if !over {
                    let d = (s[i as usize] - b'0') as u64;
                    if n > (MAX_BUFFERED_RECORD - d) / 10 {
                        over = true;
                        n = MAX_BUFFERED_RECORD + 1;
                    } else {
                        n = n * 10 + d;
                    }
                }
                i += 1;
            }
            if i == start {
                return Err(Error::Sql(0));
            }
            if i >= s.len() as u64 || s[i as usize] != b']' {
                return Err(Error::Sql(0));
            }
            i += 1;
            steps.push(JStep::Index(n));
        } else {
            return Err(Error::Sql(0));
        }
    }
    Ok(steps)
}
