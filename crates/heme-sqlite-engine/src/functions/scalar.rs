pub mod format;
pub use format::*;

use crate::*;

pub fn computed(bytes: &[u8], text: bool, tmp: &mut Bytes) -> Result<Val, Error> {
    let at = tmp.len() as u64;
    if at + bytes.len() as u64 > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    tmp.extend_from_slice(bytes);
    Ok(byte_value(
        text,
        at as u32,
        bytes.len() as u64 as u32,
        BytesIn::Computed,
    ))
}

pub fn computed_json(bytes: &[u8], tmp: &mut Bytes) -> Result<Val, Error> {
    let at = tmp.len() as u64;
    if at + bytes.len() as u64 > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    tmp.extend_from_slice(bytes);
    Ok(Val::JsonText {
        off: at as u32,
        len: bytes.len() as u64 as u32,
    })
}

pub fn storage_name(v: Val) -> String {
    match v {
        Val::Null => "null".to_string(),
        Val::Int(_) => "integer".to_string(),
        Val::Real(_) => "real".to_string(),
        Val::Text { .. } | Val::LitText { .. } | Val::AggText { .. } | Val::JsonText { .. } => {
            "text".to_string()
        }
        Val::Blob { .. } | Val::LitBlob { .. } | Val::AggBlob { .. } => "blob".to_string(),
    }
}

pub fn cast_integer(b: &[u8]) -> i64 {
    let mut i: u64 = 0;
    while i < b.len() as u64 && (is_space(b[i as usize]) || b[i as usize] == 11) {
        i += 1;
    }
    let neg = i < b.len() as u64 && b[i as usize] == b'-';
    if i < b.len() as u64 && (neg || b[i as usize] == b'+') {
        i += 1;
    }
    let mut n: i64 = 0;
    while i < b.len() as u64 && is_digit(b[i as usize]) {
        let digit: i64 = b[i as usize] as i64 - 48;
        if n > (i64::MAX - digit) / 10 {
            return if neg { i64::MIN } else { i64::MAX };
        }
        n = n * 10 + digit;
        i += 1;
    }
    if neg { 0 - n } else { n }
}

pub fn cast_value(v: Val, aff: Affinity, buf: Buf<'_>, bytes: &mut Bytes) -> Val {
    if matches!(aff, Affinity::Integer) {
        return Val::Int(integer_value(v, buf));
    }
    if matches!(aff, Affinity::Real) {
        return Val::Real(real_of(numeric(v, buf)));
    }
    if matches!(aff, Affinity::Numeric) {
        if is_num(v) {
            return v;
        }
        let n = numeric(v, buf);
        if let Val::Real(f) = n
            && f >= -2251799813685248.0
            && f < 2251799813685248.0
            && let Some(i) = real_as_exact_int(f)
        {
            return Val::Int(i);
        }
        return n;
    }
    push_val(v, buf, bytes);
    byte_value(
        matches!(aff, Affinity::Text),
        0,
        bytes.len() as u64 as u32,
        BytesIn::Computed,
    )
}

#[inline]
pub fn u8x32_to_ascii_upper(v: U8x32) -> U8x32 {
    let va = U8x32::splat(b'a');
    let vz = U8x32::splat(b'z');
    let v32 = U8x32::splat(32);
    U8x32::select(v.ge_lanes(va) & v.le_lanes(vz), v - v32, v)
}

#[inline]
pub fn u8x16_to_ascii_upper(v: U8x16) -> U8x16 {
    let va = U8x16::splat(b'a');
    let vz = U8x16::splat(b'z');
    let v32 = U8x16::splat(32);
    U8x16::select(v.ge_lanes(va) & v.le_lanes(vz), v - v32, v)
}

/// Writes ASCII-uppercased or ASCII-lowercased `src` into `dst` (leaving non-ASCII bytes verbatim).
/// Caller ensures `dst.len >= src.len` and `src` does not alias `dst`.
pub fn fold_ascii_case_into(src: &[u8], dst: &mut [u8], to_upper: bool) {
    let n = src.len() as u64;
    assert!(dst.len() as u64 >= n);
    if n >= 32 {
        let lim: u64 = n.wrapping_sub(32);
        let mut i: u64 = 0;
        if to_upper {
            while i <= lim {
                u8x32_to_ascii_upper(U8x32::load(src, i)).store(dst, i);
                i = i.wrapping_add(32);
            }
            if i < n {
                u8x32_to_ascii_upper(U8x32::load(src, lim)).store(dst, lim);
            }
        } else {
            while i <= lim {
                U8x32::load(src, i).to_ascii_lower().store(dst, i);
                i = i.wrapping_add(32);
            }
            if i < n {
                U8x32::load(src, lim).to_ascii_lower().store(dst, lim);
            }
        }
        return;
    }
    if n >= 16 {
        let tail: u64 = n.wrapping_sub(16);
        if to_upper {
            u8x16_to_ascii_upper(U8x16::load(src, 0)).store(dst, 0);
            u8x16_to_ascii_upper(U8x16::load(src, tail)).store(dst, tail);
        } else {
            U8x16::load(src, 0).to_ascii_lower().store(dst, 0);
            U8x16::load(src, tail).to_ascii_lower().store(dst, tail);
        }
        return;
    }
    let mut i: u64 = 0;
    if to_upper {
        while i < n {
            dst[i as usize] = src[i as usize].to_ascii_uppercase();
            i = i.wrapping_add(1);
        }
    } else {
        while i < n {
            dst[i as usize] = src[i as usize].to_ascii_lowercase();
            i = i.wrapping_add(1);
        }
    }
}

pub fn push_hex_upper_bytes(src: &[u8], out: &mut Bytes) {
    let n = src.len() as u64;
    if n == 0 {
        return;
    }
    let lut = b"0123456789ABCDEF";
    let _ = write_spare(out, n * 2, |w: &mut SpareWriter| {
        let mut i: u64 = 0;
        while i < n {
            let b = src[i as usize];
            w.push(lut[(b >> 4u8) as u64 as usize]);
            w.push(lut[(b & 15) as u64 as usize]);
            i += 1;
        }
    });
}

pub fn eval_unary(func: Scalar, v: Val, buf: Buf<'_>, bytes: &mut Bytes) -> Result<Val, Error> {
    if matches!(func, Scalar::TypeOf) {
        bytes.extend_from_slice(storage_name(v).as_bytes());
        return Ok(byte_value(
            true,
            0,
            bytes.len() as u64 as u32,
            BytesIn::Computed,
        ));
    }
    if matches!(v, Val::Null) && !matches!(func, Scalar::Hex) {
        return Ok(Val::Null);
    }
    if matches!(func, Scalar::BitNot) {
        return Ok(Val::Int(integer_value(v, buf) ^ -1));
    }
    if let Scalar::Cast(aff) = func {
        return Ok(cast_value(v, aff, buf, bytes));
    }
    if matches!(func, Scalar::Abs) {
        if let Val::Int(n) = v {
            if n == i64::MIN {
                return Err(Error::IntegerOverflow);
            }
            return Ok(Val::Int(if n < 0 { 0 - n } else { n }));
        }
        return Ok(Val::Real(real_of(numeric(v, buf)).abs()));
    }
    let mut ibuf = [0; 24];
    let mut repr = Bytes::new();
    let b = if let Val::Int(iv) = v {
        let ilen = write_i64(&mut ibuf, 0, iv);
        &ibuf[..ilen as usize]
    } else if is_num(v) {
        push_val(v, buf, &mut repr);
        &repr
    } else {
        val_bytes(v, buf)
    };
    if matches!(func, Scalar::Octets) || (matches!(func, Scalar::Length) && !is_text(v)) {
        return Ok(Val::Int(b.len() as u64 as i64));
    }
    if matches!(func, Scalar::Length) {
        return Ok(Val::Int(text_len_fast(b)));
    }
    if matches!(func, Scalar::Hex) {
        if b.len() as u64 > MAX_BUFFERED_RECORD / 2 {
            return Err(Error::ResourceLimit);
        }
        push_hex_upper_bytes(b, bytes);
    } else if !b.is_empty() {
        let start = bytes.len() as u64;
        bytes.extend_from_slice(b);
        let dst = &mut bytes[start as usize..(start + b.len() as u64) as usize];
        fold_ascii_case_into(b, dst, matches!(func, Scalar::Upper));
    }
    Ok(byte_value(
        true,
        0,
        bytes.len() as u64 as u32,
        BytesIn::Computed,
    ))
}

pub fn eval_case(
    q: &Query,
    row: RowView<'_>,
    simple: bool,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let base = if simple {
        eval_expr(q, row, args[0], tmp)?
    } else {
        Val::Null
    };
    let mut i: u64 = if simple { 1 } else { 0 };
    while i + 1 < args.len() as u64 {
        let when = args[i as usize];
        let v = eval_expr(q, row, when, tmp)?;
        let buf = row.buf(q, tmp);
        let hit = if simple {
            let first = args[0];
            compare(
                base,
                q.facts[first.raw as usize].aff,
                v,
                q.facts[when.raw as usize].aff,
                comparison_coll(q, first, when),
                buf,
            ) == Some(Ordering::Equal)
        } else {
            matches!(truth(v, buf), Tri::True)
        };
        if hit {
            return eval_expr(q, row, args[(i + 1) as usize], tmp);
        }
        i += 2;
    }
    eval_expr(q, row, args[i as usize], tmp)
}

pub fn extremum(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    min: bool,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let mut coll: Collation = Collation::Binary;
    for &arg in args.iter() {
        let f = q.facts[arg.raw as usize];
        if f.explicit.is_some() || f.declared.is_some() {
            coll = expr_coll(q, arg);
            break;
        }
    }
    let mut best = eval_expr(q, row, args[0], tmp)?;
    for i in 1..args.len() as u64 {
        let v = eval_expr(q, row, args[i as usize], tmp)?;
        let Some(ord) = compare(
            best,
            Affinity::None,
            v,
            Affinity::None,
            coll,
            row.buf(q, tmp),
        ) else {
            return Ok(Val::Null);
        };
        // SQLite keeps the last equal argument to min, the first equal one to max.
        if matches!(ord, Ordering::Less) != min {
            best = v;
        }
    }
    Ok(best)
}

pub fn chars(q: &Query, row: RowView<'_>, args: &[ExprId], tmp: &mut Bytes) -> Result<Val, Error> {
    let mut bytes = Bytes::new();
    for &e in args.iter() {
        let v = eval_expr(q, row, e, tmp)?;
        let cp = integer_value(v, row.buf(q, tmp));
        if cp >= 0xd800 && cp <= 0xdfff {
            // char() accepts UTF-16 surrogate numbers as three literal bytes.
            bytes.push(0xed);
            bytes.push((0x80 | ((cp >> 6) & 63)) as u8);
            bytes.push((0x80 | (cp & 63)) as u8);
        } else {
            let _ = push_scalar(
                &mut bytes,
                if cp < 0 || cp > 0x10ffff {
                    0xfffd
                } else {
                    cp as u32
                },
            );
        }
    }
    computed(&bytes, true, tmp)
}

/// Byte length of a direct physical BLOB column straight from its record header,
/// without requiring overflowing payload bytes to be loaded into `row.payload`.
#[inline]
pub fn blob_header_len(q: &Query, row: RowView<'_>, e: ExprId) -> Result<Option<i64>, Error> {
    if row.missing || !row.values.is_empty() {
        return Ok(None);
    }
    let ExprKind::Col(ci) = q.exprs[e.raw as usize].kind else {
        return Ok(None);
    };
    let end = tree_slot(row.table, ci);
    if end == 0 || row.table.cols[ci as usize].generated_virtual {
        return Ok(None);
    }
    let slot = end - 1;
    if slot >= row.types.len() as u64 {
        return Ok(None);
    }
    let serial = row.types[slot as usize];
    if !serial_is_blob(serial) {
        return Ok(None);
    }
    Ok(Some(serial_len(serial)? as i64))
}

pub fn eval_call(q: &Query, row: RowView<'_>, x: Call, tmp: &mut Bytes) -> Result<Val, Error> {
    let start = x.first as u64;
    let args = &(&q.args)[start as usize..(start + x.count as u64) as usize];
    if let Scalar::Core(f) = x.func {
        return eval_core(q, row, f, args, tmp);
    }
    if let Scalar::Math(f) = x.func {
        return eval_math(q, row, f, args, tmp);
    }
    if let Scalar::Date(f) = x.func {
        return eval_date(q, row, f, args, tmp);
    }
    if let Scalar::Json(f) = x.func {
        return eval_json(q, row, f, args, tmp);
    }
    if matches!(
        x.func,
        Scalar::SimpleCase | Scalar::SearchedCase | Scalar::If
    ) {
        return eval_case(q, row, matches!(x.func, Scalar::SimpleCase), args, tmp);
    }
    if matches!(x.func, Scalar::Char) {
        return chars(q, row, args, tmp);
    }
    if matches!(x.func, Scalar::Least | Scalar::Greatest) {
        return extremum(q, row, args, matches!(x.func, Scalar::Least), tmp);
    }
    if matches!(x.func, Scalar::Coalesce) {
        for &e in args.iter() {
            let v = eval_expr(q, row, e, tmp)?;
            if !matches!(v, Val::Null) {
                return Ok(v);
            }
        }
        return Ok(Val::Null);
    }
    if matches!(x.func, Scalar::Length)
        && args.len() == 1
        && let Some(n) = blob_header_len(q, row, args[0])?
    {
        return Ok(Val::Int(n));
    }
    let v = eval_expr(q, row, args[0], tmp)?;
    if matches!(x.func, Scalar::NullIf) {
        let b = eval_expr(q, row, args[1], tmp)?;
        let coll = comparison_coll(q, args[0], args[1]);
        if compare(v, Affinity::None, b, Affinity::None, coll, row.buf(q, tmp))
            == Some(Ordering::Equal)
        {
            return Ok(Val::Null);
        }
        return Ok(v);
    }
    if matches!(x.func, Scalar::TypeOf) {
        return computed(storage_name(v).as_bytes(), true, tmp);
    }
    if !matches!(v, Val::Null) && !is_num(v) && matches!(x.func, Scalar::Upper | Scalar::Lower) {
        let raw = val_bytes(v, row.buf(q, tmp));
        if raw.len() <= 64 {
            let mut sb = [0; 64];
            fold_ascii_case_into(raw, &mut sb[..raw.len()], matches!(x.func, Scalar::Upper));
            return computed(&sb[..raw.len()], true, tmp);
        }
    }
    let mut result = Bytes::new();
    let out = eval_unary(x.func, v, row.buf(q, tmp), &mut result)?;
    if matches!(out, Val::AggText { .. } | Val::AggBlob { .. }) {
        return computed(&result, is_text(out), tmp);
    }
    Ok(out)
}

/// Advances `i` past one UTF-8 scalar in `t` (1..4 bytes, clamped to `t.len`).
pub fn utf8_step(t: &[u8], i: u64) -> u64 {
    let lead = t[i as usize];
    let w: u64 = if lead < 0x80 {
        1
    } else if (lead & 0xE0) == 0xC0 {
        2
    } else if (lead & 0xF0) == 0xE0 {
        3
    } else if (lead & 0xF8) == 0xF0 {
        4
    } else {
        1
    };
    if w > t.len() as u64 - i {
        t.len() as u64
    } else {
        i + w
    }
}

/// ASCII case-insensitive equality of `text[off..off+needle.len]` against `needle`.
#[inline]
pub fn like_eq_ci(text: &[u8], off: u64, needle: &[u8]) -> bool {
    let n = needle.len() as u64;
    let mut i: u64 = 0;
    while i.wrapping_add(32) <= n {
        let a = U8x32::load(text, off.wrapping_add(i)).to_ascii_lower();
        let b = U8x32::load(needle, i).to_ascii_lower();
        if a.ne_lanes(b).bitmask() != 0 {
            return false;
        }
        i = i.wrapping_add(32);
    }
    if i.wrapping_add(16) <= n {
        let a = U8x16::load(text, off.wrapping_add(i)).to_ascii_lower();
        let b = U8x16::load(needle, i).to_ascii_lower();
        if a.ne_lanes(b).bitmask() != 0 {
            return false;
        }
        i = i.wrapping_add(16);
    }
    while i < n {
        if text[off.wrapping_add(i) as usize].to_ascii_lowercase()
            != needle[i as usize].to_ascii_lowercase()
        {
            return false;
        }
        i = i.wrapping_add(1);
    }
    true
}

/// ASCII case-insensitive equality of `text[off..off+needle.len]` against `needle`,
/// deducting each compared byte from `rem` and returning `.None` if `rem` runs out.
#[inline]
pub fn like_eq_ci_budget(text: &[u8], off: u64, needle: &[u8], rem: &mut u64) -> Option<bool> {
    let n = needle.len() as u64;
    let mut i: u64 = 0;
    while i.wrapping_add(32) <= n && *rem >= 32 {
        let a = U8x32::load(text, off.wrapping_add(i)).to_ascii_lower();
        let b = U8x32::load(needle, i).to_ascii_lower();
        let diff = a.ne_lanes(b).bitmask();
        if diff != 0 {
            *rem = (*rem).wrapping_sub((diff.trailing_zeros() as u32 as u64).wrapping_add(1));
            return Some(false);
        }
        *rem = (*rem).wrapping_sub(32);
        i = i.wrapping_add(32);
    }
    if i.wrapping_add(16) <= n && *rem >= 16 {
        let a = U8x16::load(text, off.wrapping_add(i)).to_ascii_lower();
        let b = U8x16::load(needle, i).to_ascii_lower();
        let diff = a.ne_lanes(b).bitmask();
        if diff != 0 {
            *rem = (*rem).wrapping_sub((diff.trailing_zeros() as u32 as u64).wrapping_add(1));
            return Some(false);
        }
        *rem = (*rem).wrapping_sub(16);
        i = i.wrapping_add(16);
    }
    while i < n {
        if *rem == 0 {
            return None;
        }
        *rem = (*rem).wrapping_sub(1);
        if text[off.wrapping_add(i) as usize].to_ascii_lowercase()
            != needle[i as usize].to_ascii_lowercase()
        {
            return Some(false);
        }
        i = i.wrapping_add(1);
    }
    Some(true)
}

/// ASCII case-insensitive substring search using first-and-last-byte SIMD filtering.
/// Caller guarantees `needle.len >= 1` and either a pure-ASCII `needle` or valid UTF-8
/// `text` and `needle` (so every hit aligns with SQLite's UTF-8 scalar boundaries).
/// Deducts scanned positions and inner byte comparisons from `rem`, returning `.None`
/// if `rem` runs out.
pub fn like_contains_ci(text: &[u8], needle: &[u8], rem: &mut u64) -> Option<bool> {
    let n = needle.len() as u64;
    if (text.len() as u64) < n {
        return Some(false);
    }
    let f = needle[0].to_ascii_lowercase();
    let f_mask: u8 = if f.wrapping_sub(97) < 26 { 0x20 } else { 0 };
    if n == 1 {
        if text.len() as u64 > *rem {
            return None;
        }
        *rem = (*rem).wrapping_sub(text.len() as u64);
        if f_mask == 0 {
            return Some(find_byte(text, 0, text.len() as u64, f) < text.len() as u64);
        }
        return Some(
            find_byte2(text, 0, text.len() as u64, f, f.wrapping_sub(32)) < text.len() as u64,
        );
    }
    let last_off: u64 = n.wrapping_sub(1);
    let limit: u64 = (text.len() as u64).wrapping_sub(last_off);
    if limit > *rem {
        return None;
    }
    *rem = (*rem).wrapping_sub(limit);
    let l = needle[last_off as usize].to_ascii_lowercase();
    let l_mask: u8 = if l.wrapping_sub(97) < 26 { 0x20 } else { 0 };
    let mid = &needle[1..last_off as usize];
    let mut i: u64 = 0;
    if limit >= 32 {
        let vf = U8x32::splat(f);
        let vfm = U8x32::splat(f_mask);
        let vl = U8x32::splat(l);
        let vlm = U8x32::splat(l_mask);
        while i.wrapping_add(32) <= limit {
            let mf = (U8x32::load(text, i) | vfm).eq_lanes(vf);
            let ml = (U8x32::load(text, i.wrapping_add(last_off)) | vlm).eq_lanes(vl);
            let mut m = (mf & ml).bitmask();
            while m != 0 {
                let pos = i.wrapping_add(m.trailing_zeros() as u32 as u64);
                if mid.is_empty() {
                    return Some(true);
                }
                let Some(eq) = like_eq_ci_budget(text, pos.wrapping_add(1), mid, rem) else {
                    return None;
                };
                if eq {
                    return Some(true);
                }
                m &= m.wrapping_sub(1);
            }
            i = i.wrapping_add(32);
        }
    }
    if i.wrapping_add(16) <= limit {
        let vf = U8x16::splat(f);
        let vfm = U8x16::splat(f_mask);
        let vl = U8x16::splat(l);
        let vlm = U8x16::splat(l_mask);
        let mf = (U8x16::load(text, i) | vfm).eq_lanes(vf);
        let ml = (U8x16::load(text, i.wrapping_add(last_off)) | vlm).eq_lanes(vl);
        let mut m = (mf & ml).bitmask();
        while m != 0 {
            let pos = i.wrapping_add(m.trailing_zeros() as u32 as u64);
            if mid.is_empty() {
                return Some(true);
            }
            let Some(eq) = like_eq_ci_budget(text, pos.wrapping_add(1), mid, rem) else {
                return None;
            };
            if eq {
                return Some(true);
            }
            m &= m.wrapping_sub(1);
        }
        i = i.wrapping_add(16);
    }
    while i < limit {
        if ((text[i as usize] | f_mask) == f)
            && ((text[i.wrapping_add(last_off) as usize] | l_mask) == l)
        {
            if mid.is_empty() {
                return Some(true);
            }
            let Some(eq) = like_eq_ci_budget(text, i.wrapping_add(1), mid, rem) else {
                return None;
            };
            if eq {
                return Some(true);
            }
        }
        i = i.wrapping_add(1);
    }
    Some(false)
}

/// Byte length of `pat` before its first NUL, using an inline loop for short patterns.
#[inline]
pub fn like_pat_len_inline(pat: &[u8]) -> u64 {
    if pat.len() > 64 {
        return until_nul(pat).len() as u64;
    }
    let mut i: u64 = 0;
    while i < pat.len() as u64 && pat[i as usize] != 0 {
        i = i.wrapping_add(1);
    }
    i
}

/// Fast path for unescaped `LIKE` patterns with no internal wildcards.
/// Pure-ASCII needles match bytewise even on malformed input because SQLite's
/// UTF-8 reader never decodes a non-ASCII sequence below `0x80`. Valid RFC 3629
/// non-ASCII needles use the same bytewise matching when the input cannot fuse
/// or alias through malformed UTF-8.
#[inline]
pub fn like_fast_raw(raw_text: &[u8], pat: &[u8]) -> Result<Option<bool>, Error> {
    let mut p0: u64 = 0;
    while p0 < pat.len() as u64 && pat[p0 as usize] == b'%' {
        p0 = p0.wrapping_add(1);
    }
    let lead_pct = p0 > 0;
    if p0 == pat.len() as u64 {
        return Ok(Some(lead_pct || raw_text.is_empty() || raw_text[0] == 0));
    }
    let mut p1 = pat.len() as u64;
    while p1 > p0 && pat[p1.wrapping_sub(1) as usize] == b'%' {
        p1 = p1.wrapping_sub(1);
    }
    let trail_pct = p1 < pat.len() as u64;
    let mut wild = p0;
    let mut hi: u8 = 0;
    if p1.wrapping_sub(p0) <= 64 {
        while wild < p1 {
            let b = pat[wild as usize];
            if b == b'%' || b == b'_' {
                break;
            }
            hi |= b;
            wild = wild.wrapping_add(1);
        }
    } else {
        wild = find_byte2(pat, p0, p1, b'%', b'_');
        if wild == p1 {
            let mut j = p0;
            while j < p1 {
                hi |= pat[j as usize];
                j = j.wrapping_add(1);
            }
        }
    }
    if wild != p1 {
        return Ok(None);
    }
    let needle = &pat[p0 as usize..p1 as usize];
    if (hi & 0x80) != 0 {
        if !std::str::from_utf8(needle).is_ok() {
            return Ok(None);
        }
        if !lead_pct {
            if raw_text.len() >= needle.len() && like_eq_ci(raw_text, 0, needle) {
                let at_end = raw_text.len() == needle.len() || raw_text[needle.len()] == 0;
                if !trail_pct {
                    if at_end {
                        return Ok(Some(true));
                    }
                } else if at_end
                    || needle[(needle.len() as u64).wrapping_sub(1) as usize] < 0x80
                    || (raw_text[needle.len()] & 0xC0) != 0x80
                {
                    return Ok(Some(true));
                }
            }
            return Ok(None);
        }
        let text = until_nul(raw_text);
        if !trail_pct {
            if text.len() >= needle.len()
                && like_eq_ci(
                    text,
                    (text.len() as u64).wrapping_sub(needle.len() as u64),
                    needle,
                )
            {
                return Ok(Some(true));
            }
            return Ok(if std::str::from_utf8(text).is_ok() {
                Some(false)
            } else {
                None
            });
        }
        if !std::str::from_utf8(text).is_ok() {
            return Ok(None);
        }
        let mut rem = pattern_step_limit(text.len() as u64, pat.len() as u64);
        let Some(hit) = like_contains_ci(text, needle, &mut rem) else {
            return Err(Error::ResourceLimit);
        };
        return Ok(Some(hit));
    }
    if !lead_pct {
        if raw_text.len() < needle.len() || !like_eq_ci(raw_text, 0, needle) {
            return Ok(Some(false));
        }
        // `pat` is NUL-free, so matching bytes in `raw_text[0..needle.len]` are NUL-free too.
        if trail_pct {
            return Ok(Some(true));
        }
        return Ok(Some(
            raw_text.len() == needle.len() || raw_text[needle.len()] == 0,
        ));
    }
    if !trail_pct {
        if raw_text.len() < needle.len() {
            return Ok(Some(false));
        }
        let text = until_nul(raw_text);
        return Ok(Some(
            text.len() >= needle.len()
                && like_eq_ci(
                    text,
                    (text.len() as u64).wrapping_sub(needle.len() as u64),
                    needle,
                ),
        ));
    }
    let raw_limit = pattern_step_limit(raw_text.len() as u64, pat.len() as u64);
    let mut rem = raw_limit;
    let hit_raw = like_contains_ci(raw_text, needle, &mut rem);
    let used: u64 = raw_limit.wrapping_sub(rem);
    // Post-NUL padding inflates `raw_limit`; skip `until_nul` on a miss only when
    // the pre-NUL slice cannot exceed `pattern_step_limit(text.len, pat.len)`.
    if matches!(hit_raw, Some(false))
        && ((needle.len() as u64) <= LIKE_FAST_CONTAINS_MAX_NEEDLE
            || used <= pattern_step_limit(0, pat.len() as u64))
    {
        return Ok(Some(false));
    }
    let text = until_nul(raw_text);
    if text.len() == raw_text.len() {
        let Some(hit) = hit_raw else {
            return Err(Error::ResourceLimit);
        };
        return Ok(Some(hit));
    }
    let mut text_rem = pattern_step_limit(text.len() as u64, pat.len() as u64);
    let Some(hit) = like_contains_ci(text, needle, &mut text_rem) else {
        return Err(Error::ResourceLimit);
    };
    Ok(Some(hit))
}

pub const MAX_PATTERN_BYTES: u64 = 50_000;

pub const PATTERN_STEP_BASE: u64 = 1_000_000;

pub const PATTERN_STEP_PER_BYTE: u64 = 8;

/// Longest contains needle guaranteed to stay within `pattern_step_limit` for any text length
/// (`(T - n + 1) * (n - 1) <= PATTERN_STEP_PER_BYTE * T`).
pub const LIKE_FAST_CONTAINS_MAX_NEEDLE: u64 = PATTERN_STEP_PER_BYTE + 1;

pub fn check_pattern_len(len: u64) -> Result<(), Error> {
    if len > MAX_PATTERN_BYTES {
        return Err(Error::ResourceLimit);
    };
    Ok(())
}

pub fn pattern_step_limit(text_len: u64, pat_len: u64) -> u64 {
    PATTERN_STEP_BASE + PATTERN_STEP_PER_BYTE * (text_len + pat_len)
}

/// Match `text` against `pat` using SQLite's `LIKE` rules with an optional escape scalar.
/// Unescaped patterns without internal wildcards (`%`, `a`, `a%`, `%a`, `%a%`)
/// take a direct SIMD-assisted path while bounding contains scans by `pattern_step_limit`.
pub fn like_match(text: &[u8], pat: &[u8], escape: &[u8]) -> Result<bool, Error> {
    check_pattern_len(pat.len() as u64)?;
    if escape.is_empty()
        && until_nul(text).len() == text.len()
        && until_nul(pat).len() == pat.len()
        && let Some(hit) = like_fast_raw(text, pat)?
    {
        return Ok(hit);
    }
    like_match_general(text, pat, escape)
}

/// Only the most recent `%` needs a retry point. A retry always consumes one
/// UTF-8 scalar: no recursive calls, exponential branches or growth with depth.
pub fn like_match_general(text: &[u8], pat: &[u8], escape: &[u8]) -> Result<bool, Error> {
    let has_esc = !escape.is_empty();
    let esc_cp: u32 = if has_esc {
        sqlite_utf8_read(escape, 0).0
    } else {
        0
    };
    let mut t: u64 = 0;
    let mut p: u64 = 0;
    if !has_esc {
        let mut pref: u64 = 0;
        while pref < pat.len() as u64
            && pat[pref as usize] < 0x80
            && pat[pref as usize] != b'%'
            && pat[pref as usize] != b'_'
        {
            pref += 1;
        }
        if pref > 0 {
            if (text.len() as u64) < pref || !like_eq_ci(text, 0, &pat[..pref as usize]) {
                return Ok(false);
            }
            t = pref;
            p = pref;
        }
    }
    let mut retry: Option<u64> = None;
    let mut skip: u64 = 0;
    let mut steps: u64 = 0;
    let limit = pattern_step_limit(text.len() as u64, pat.len() as u64);
    while p < pat.len() as u64 || t < text.len() as u64 {
        steps += 1;
        if steps > limit {
            return Err(Error::ResourceLimit);
        }
        if p < pat.len() as u64 {
            let (mut pc, mut next_p) = if pat[p as usize] < 0x80 {
                (pat[p as usize] as u32, p + 1)
            } else {
                sqlite_utf8_read(pat, p)
            };
            let escaped = has_esc && pc == esc_cp;
            if escaped {
                p = next_p;
                if p >= pat.len() as u64 {
                    return Ok(false);
                }
                let (epc, enext) = if pat[p as usize] < 0x80 {
                    (pat[p as usize] as u32, p + 1)
                } else {
                    sqlite_utf8_read(pat, p)
                };
                pc = epc;
                next_p = enext;
            }
            if !escaped && pc == 37 {
                p = next_p;
                if !has_esc {
                    while p < pat.len() as u64 && pat[p as usize] == b'%' {
                        p += 1;
                    }
                }
                if p == pat.len() as u64 {
                    return Ok(true);
                }
                retry = Some(p);
                skip = t;
                continue;
            }
            if t < text.len() as u64 {
                if !escaped && pc == 95 {
                    t = sqlite_utf8_step(text, t);
                    p = next_p;
                    continue;
                }
                let tb = text[t as usize];
                if pc < 0x80 && tb < 0x80 {
                    if (pc as u8).to_ascii_lowercase() == tb.to_ascii_lowercase() {
                        t += 1;
                        p = next_p;
                        continue;
                    }
                } else if pc >= 0x80 && tb >= 0x80 {
                    let (tc, next_t) = sqlite_utf8_read(text, t);
                    if tc == pc {
                        t = next_t;
                        p = next_p;
                        continue;
                    }
                }
            }
        }
        let Some(again) = retry else {
            return Ok(false);
        };
        if skip == text.len() as u64 {
            return Ok(false);
        }
        skip = sqlite_utf8_step(text, skip);
        t = skip;
        p = again;
    }
    Ok(true)
}

pub fn like_bytes<'a>(v: Val, buf: Buf<'a>, rendered: &'a mut Bytes) -> &'a [u8] {
    if is_num(v) {
        push_val(v, buf, rendered);
        return rendered;
    }
    val_bytes(v, buf)
}

pub fn eval_like(q: &Query, row: RowView<'_>, x: LikeArg, tmp: &mut Bytes) -> Result<Val, Error> {
    let a = match q.exprs[x.operand.raw as usize].kind {
        ExprKind::Col(ci) => read_col(q, row, ci, tmp)?,
        _ => eval_expr(q, row, x.operand, tmp)?,
    };
    let b = match q.exprs[x.pattern.raw as usize].kind {
        ExprKind::Lit(v) => v,
        _ => eval_expr(q, row, x.pattern, tmp)?,
    };
    if x.escape.is_none() {
        if matches!(b, Val::Null) {
            return Ok(Val::Null);
        }
        let buf = row.buf(q, tmp);
        if !is_num(a) && !is_num(b) {
            let raw_pat = val_bytes(b, buf);
            check_pattern_len(raw_pat.len() as u64)?;
            if matches!(a, Val::Null) {
                return Ok(Val::Null);
            }
            let pat = &raw_pat[..like_pat_len_inline(raw_pat) as usize];
            let raw = val_bytes(a, buf);
            if let Some(hit) = like_fast_raw(raw, pat)? {
                return Ok(truth_int(hit != x.negated));
            }
            return Ok(truth_int(
                like_match_general(until_nul(raw), pat, b"")? != x.negated,
            ));
        }
    }
    eval_like_slow(q, row, x, a, b, tmp)
}

pub fn eval_like_slow(
    q: &Query,
    row: RowView<'_>,
    x: LikeArg,
    a: Val,
    b: Val,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let esc = if let Some(e) = x.escape {
        eval_expr(q, row, e, tmp)?
    } else {
        Val::Null
    };
    let b2 = row.buf(q, tmp);
    let mut right = Bytes::new();
    let pat: &[u8] = if matches!(b, Val::Null) {
        &b""[..]
    } else {
        like_bytes(b, b2, &mut right)
    };
    check_pattern_len(pat.len() as u64)?;
    let mut extra = Bytes::new();
    let e = if x.escape.is_some() {
        if matches!(esc, Val::Null) {
            return Ok(Val::Null);
        }
        until_nul(like_bytes(esc, b2, &mut extra))
    } else {
        &b""[..]
    };
    if x.escape.is_some() && (e.is_empty() || sqlite_utf8_step(e, 0) != e.len() as u64) {
        return Err(Error::Unsupported);
    }
    if matches!(a, Val::Null) || matches!(b, Val::Null) {
        return Ok(Val::Null);
    }
    let mut left = Bytes::new();
    let text = like_bytes(a, b2, &mut left);
    Ok(truth_int(
        like_match(until_nul(text), until_nul(pat), e)? != x.negated,
    ))
}

// ---- SQL scalar helpers -------------------------------------------------------
pub fn arg_at(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    i: u64,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    if i >= args.len() as u64 {
        return Ok(Val::Null);
    }
    eval_expr(q, row, args[i as usize], tmp)
}

pub fn arg_text<'a>(v: Val, buf: Buf<'a>, rendered: &'a mut Bytes) -> &'a [u8] {
    if matches!(v, Val::Null) {
        return b"";
    }
    if is_num(v) {
        push_val(v, buf, rendered);
        return rendered;
    }
    val_bytes(v, buf)
}

pub fn utf8_count(b: &[u8]) -> u64 {
    let mut i: u64 = 0;
    let mut n: u64 = 0;
    while i < b.len() as u64 {
        let stop = find_non_ascii(b, i, b.len() as u64);
        n += stop - i;
        i = stop;
        if i < b.len() as u64 {
            i = utf8_step(b, i);
            n += 1;
        }
    }
    n
}

pub fn utf8_offset(b: &[u8], chars: u64) -> u64 {
    let mut i: u64 = 0;
    let mut n: u64 = 0;
    while i < b.len() as u64 && n < chars {
        let rem: u64 = chars - n;
        let lim: u64 = if rem < b.len() as u64 - i {
            i + rem
        } else {
            b.len() as u64
        };
        let stop = find_non_ascii(b, i, lim);
        n += stop - i;
        i = stop;
        if i < b.len() as u64 && n < chars {
            i = utf8_step(b, i);
            n += 1;
        }
    }
    i
}

pub fn find_bytes(hay: &[u8], needle: &[u8], from: u64) -> Option<u64> {
    if needle.is_empty() {
        return Some(from);
    }
    if from > hay.len() as u64 || needle.len() as u64 > hay.len() as u64 - from {
        return None;
    }
    let first = needle[0];
    let rest = &needle[1..];
    let last_start = hay.len() as u64 - needle.len() as u64;
    let mut at = from;
    let mut compared: u64 = 0;
    loop {
        at = find_byte(hay, at, last_start + 1, first);
        if at > last_start {
            return None;
        }
        let same = common_prefix_len(&hay[at as usize + 1..], rest);
        if same >= rest.len() as u64 {
            return Some(at);
        }
        // Blood compares up to the whole needle at each offset. Long runs of repeated bytes would
        // take the product of both lengths, so those are searched another way.
        compared += same;
        at += 1;
        if compared > 4096 + 4 * (at - from) {
            return find_bytes_linear(hay, needle, at);
        }
    }
}

/// `find_bytes` in time that only grows with the two lengths (Knuth, Morris and Pratt).
#[cold]
fn find_bytes_linear(hay: &[u8], needle: &[u8], from: u64) -> Option<u64> {
    // `fall[i]` is the longest proper prefix of the needle that also ends its first `i + 1` bytes.
    let mut fall: Vec<u32> = vec![0; needle.len()];
    let mut n: usize = 0;
    for i in 1..needle.len() {
        while n > 0 && needle[i] != needle[n] {
            n = fall[n - 1] as usize;
        }
        n += usize::from(needle[i] == needle[n]);
        fall[i] = n as u32;
    }
    let mut n: usize = 0;
    for (i, &b) in hay.iter().enumerate().skip(from as usize) {
        while n > 0 && b != needle[n] {
            n = fall[n - 1] as usize;
        }
        n += usize::from(b == needle[n]);
        if n == needle.len() {
            return Some((i + 1 - n) as u64);
        }
    }
    None
}

pub fn val_real_whole(v: Val, buf: Buf<'_>) -> Option<f64> {
    if is_num(v) {
        return Some(real_of(v));
    }
    if !is_text(v) {
        return None;
    }
    Some(real_of(parse_numeric(val_bytes(v, buf), true)?))
}

pub fn wrap_add_i64(a: i64, b: i64) -> i64 {
    (a as u64).wrapping_add(b as u64) as i64
}

pub fn wrap_sub_i64(a: i64, b: i64) -> i64 {
    (a as u64).wrapping_sub(b as u64) as i64
}

pub fn push_bounded(out: &mut Bytes, chunk: &[u8]) -> Result<(), Error> {
    if chunk.len() as u64 > MAX_BUFFERED_RECORD
        || out.len() as u64 > MAX_BUFFERED_RECORD - chunk.len() as u64
    {
        return Err(Error::ResourceLimit);
    }
    out.extend_from_slice(chunk);
    Ok(())
}

pub fn eval_substr(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let x = arg_at(q, row, args, 0, tmp)?;
    let y = arg_at(q, row, args, 1, tmp)?;
    let z = arg_at(q, row, args, 2, tmp)?;
    if matches!(x, Val::Null)
        || matches!(y, Val::Null)
        || (args.len() > 2 && matches!(z, Val::Null))
    {
        return Ok(Val::Null);
    }
    let buf = row.buf(q, tmp);
    let blob = class_rank(x) == 3;
    let mut rendered = Bytes::new();
    let data = if blob {
        val_bytes(x, buf)
    } else {
        until_nul(arg_text(x, buf, &mut rendered))
    };
    let first_non_ascii: u64 = if blob {
        data.len() as u64
    } else {
        find_non_ascii(data, 0, data.len() as u64)
    };
    let byte_indexed = first_non_ascii == data.len() as u64;
    let n: i64 = if byte_indexed {
        data.len() as u64 as i64
    } else {
        (first_non_ascii + utf8_count(&data[first_non_ascii as usize..data.len()])) as i64
    };
    let mut mut_p1 = integer_value(y, buf);
    let mut mut_p2: i64 = if args.len() > 2 {
        integer_value(z, buf)
    } else {
        n + 1
    };
    let neg_p2 = mut_p2 < 0;
    if mut_p1 < 0 {
        mut_p1 = wrap_add_i64(mut_p1, n);
        if mut_p1 < 0 {
            if args.len() > 2 {
                if neg_p2 {
                    mut_p2 = 0;
                } else {
                    mut_p2 = wrap_add_i64(mut_p2, mut_p1);
                    if mut_p2 < 0 {
                        mut_p2 = 0;
                    }
                }
            }
            mut_p1 = 0;
        }
    } else if mut_p1 > 0 {
        mut_p1 -= 1;
    } else if mut_p2 > 0 {
        mut_p2 -= 1;
    }
    if neg_p2 {
        mut_p1 = wrap_add_i64(mut_p1, mut_p2);
        if mut_p1 < 0 {
            mut_p2 = wrap_sub_i64(mut_p2, mut_p1);
            mut_p1 = 0;
        }
        mut_p2 = wrap_sub_i64(0, mut_p2);
    }
    if mut_p1 < 0 {
        mut_p1 = 0;
    }
    if mut_p1 > n {
        mut_p1 = n;
    }
    if mut_p2 > n - mut_p1 {
        mut_p2 = n - mut_p1;
    }
    if mut_p2 < 0 {
        mut_p2 = 0;
    }
    let take = mut_p2 as u64;
    if take == 0 {
        return computed(b"", !blob, tmp);
    }
    let start: u64 = if byte_indexed {
        mut_p1 as u64
    } else {
        utf8_offset(data, mut_p1 as u64)
    };
    let end: u64 = if byte_indexed {
        start + take
    } else {
        start + utf8_offset(&data[start as usize..data.len()], take)
    };
    if start == 0
        && matches!(
            x,
            Val::Text { .. }
                | Val::LitText { .. }
                | Val::AggText { .. }
                | Val::Blob { .. }
                | Val::LitBlob { .. }
                | Val::AggBlob { .. }
        )
        && end == val_bytes(x, buf).len() as u64
    {
        return Ok(x);
    }
    let mut out = Bytes::with_capacity((end - start) as usize);
    out.extend_from_slice(&data[start as usize..end as usize]);
    computed(&out, !blob, tmp)
}

/// Counts non-continuation UTF-8 bytes, matching SQLite's character step in `instr` and `printf("%!...")`.
pub fn utf8_noncont_count(b: &[u8]) -> u64 {
    let mut i: u64 = 0;
    let mut n: u64 = 0;
    while i < b.len() as u64 {
        let stop = find_non_ascii(b, i, b.len() as u64);
        n += stop - i;
        i = stop;
        while i < b.len() as u64 && b[i as usize] >= 0x80 {
            if (b[i as usize] & 0xC0) != 0x80 {
                n += 1;
            }
            i += 1;
        }
    }
    n
}

pub fn eval_instr(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let a = arg_at(q, row, args, 0, tmp)?;
    let b = arg_at(q, row, args, 1, tmp)?;
    if matches!(a, Val::Null) || matches!(b, Val::Null) {
        return Ok(Val::Null);
    }
    let buf = row.buf(q, tmp);
    if class_rank(a) == 3 && class_rank(b) == 3 {
        let hay = val_bytes(a, buf);
        let needle = val_bytes(b, buf);
        let Some(at) = find_bytes(hay, needle, 0) else {
            return Ok(Val::Int(0));
        };
        return Ok(Val::Int((at + 1) as i64));
    }
    let mut ra = Bytes::new();
    let mut rb = Bytes::new();
    let hay = arg_text(a, buf, &mut ra);
    let needle = arg_text(b, buf, &mut rb);
    let mut from: u64 = 0;
    loop {
        let Some(at) = find_bytes(hay, needle, from) else {
            return Ok(Val::Int(0));
        };
        if at == 0 {
            return Ok(Val::Int(1));
        }
        if (hay[at as usize] & 0xC0) != 0x80 {
            return Ok(Val::Int(
                (2 + utf8_noncont_count(&hay[1..at as usize])) as i64,
            ));
        }
        from = at + 1;
    }
}

/// Only numbers need new storage: the other arguments already name a range of bytes.
pub fn arg_text_range(
    x: Val,
    rendered: &Bytes,
    start: u64,
    end: u64,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let skip = start as u32;
    let len = (end - start) as u32;
    match x {
        Val::Text { off, .. } | Val::Blob { off, .. } => Ok(Val::Text {
            off: off + skip,
            len,
        }),
        Val::LitText { off, .. } | Val::LitBlob { off, .. } => Ok(Val::LitText {
            off: off + skip,
            len,
        }),
        Val::AggText { off, .. } | Val::AggBlob { off, .. } | Val::JsonText { off, .. } => {
            Ok(Val::AggText {
                off: off + skip,
                len,
            })
        }
        Val::Int(_) | Val::Real(_) => computed(&rendered[start as usize..end as usize], true, tmp),
        Val::Null => Ok(Val::Null),
    }
}

pub fn eval_replace(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let x = arg_at(q, row, args, 0, tmp)?;
    let y = arg_at(q, row, args, 1, tmp)?;
    let z = arg_at(q, row, args, 2, tmp)?;
    if matches!(x, Val::Null) || matches!(y, Val::Null) {
        return Ok(Val::Null);
    }
    let buf = row.buf(q, tmp);
    let mut rx = Bytes::new();
    let mut ry = Bytes::new();
    let src = arg_text(x, buf, &mut rx);
    let pat = arg_text(y, buf, &mut ry);
    // SQLite 3.55 checks the pattern's first byte before inspecting a NULL
    // replacement. Everywhere else all three arguments use their full byte lengths.
    let mut hit = if pat.is_empty() || pat[0] == 0 {
        None
    } else {
        if matches!(z, Val::Null) {
            return Ok(Val::Null);
        }
        find_bytes(src, pat, 0)
    };
    let Some(first) = hit else {
        let len = src.len() as u64;
        return arg_text_range(x, &rx, 0, len, tmp);
    };
    let mut rz = Bytes::new();
    let rep = arg_text(z, buf, &mut rz);
    let cap = if rep.len() < pat.len() {
        first + rep.len() as u64
    } else {
        src.len() as u64 - pat.len() as u64 + rep.len() as u64
    };
    if cap > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    let mut out = Bytes::with_capacity(cap as usize);
    let mut at: u64 = 0;
    while let Some(pos) = hit {
        if pos > at {
            push_bounded(&mut out, &src[at as usize..pos as usize])?;
        }
        push_bounded(&mut out, rep)?;
        at = pos + pat.len() as u64;
        hit = find_bytes(src, pat, at);
    }
    push_bounded(&mut out, &src[at as usize..])?;
    computed(&out, true, tmp)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimSides {
    Both,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub enum TrimEdge {
    Left,
    Right,
}

pub fn trim_width(src: &[u8], set: &[u8], edge: TrimEdge) -> Option<u64> {
    let mut i: u64 = 0;
    while i < set.len() as u64 {
        let next = sqlite_utf8_step(set, i);
        let ch = &set[i as usize..next as usize];
        let matched = if matches!(edge, TrimEdge::Right) {
            src.ends_with(ch)
        } else {
            src.starts_with(ch)
        };
        if matched {
            return Some(next - i);
        }
        i = next;
    }
    None
}

pub fn eval_trim(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
    side: TrimSides,
) -> Result<Val, Error> {
    let x = arg_at(q, row, args, 0, tmp)?;
    if matches!(x, Val::Null) {
        return Ok(Val::Null);
    }
    let y = arg_at(q, row, args, 1, tmp)?;
    if args.len() > 1 && matches!(y, Val::Null) {
        return Ok(Val::Null);
    }
    let buf = row.buf(q, tmp);
    let mut rx = Bytes::new();
    let mut ry = Bytes::new();
    let src = arg_text(x, buf, &mut rx);
    let set = if args.len() > 1 {
        until_nul(arg_text(y, buf, &mut ry))
    } else {
        &b" "[..]
    };
    let mut start: u64 = 0;
    let mut end = src.len() as u64;
    if set.len() == 1 {
        if side != TrimSides::Right {
            while start < end && src[start as usize] == set[0] {
                start += 1;
            }
        }
        if side != TrimSides::Left {
            while end > start && src[(end - 1) as usize] == set[0] {
                end -= 1;
            }
        }
    } else if set.len() > 1 {
        while side != TrimSides::Right && start < end {
            let Some(width) = trim_width(&src[start as usize..end as usize], set, TrimEdge::Left)
            else {
                break;
            };
            start += width;
        }
        while side != TrimSides::Left && end > start {
            let Some(width) = trim_width(&src[start as usize..end as usize], set, TrimEdge::Right)
            else {
                break;
            };
            end -= width;
        }
    }
    arg_text_range(x, &rx, start, end, tmp)
}

pub fn eval_round(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let x = arg_at(q, row, args, 0, tmp)?;
    let y = if args.len() > 1 {
        arg_at(q, row, args, 1, tmp)?
    } else {
        Val::Int(0)
    };
    if matches!(x, Val::Null) || (args.len() > 1 && matches!(y, Val::Null)) {
        return Ok(Val::Null);
    }
    let buf = row.buf(q, tmp);
    let xf = real_of(numeric(x, buf));
    let mut mut_places: i64 = if args.len() > 1 {
        integer_value(y, buf)
    } else {
        0
    };
    if mut_places < 0 {
        mut_places = 0;
    }
    if xf.is_nan() {
        return Ok(Val::Null);
    }
    if xf.is_infinite() {
        return Ok(Val::Real(xf));
    }
    if mut_places > 30 {
        return Ok(Val::Real(xf));
    }
    let p: u64 = if mut_places as u64 > 18 {
        18
    } else {
        mut_places as u64
    };
    let mut fixed = Bytes::new();
    push_f64_fixed(&mut fixed, xf, p);
    let r = parse_f64_opt(std::str::from_utf8(&fixed).unwrap_or_default());
    match r {
        Some(v) => Ok(Val::Real(v)),
        None => Ok(Val::Real(xf)),
    }
}

pub fn eval_sign(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let x = arg_at(q, row, args, 0, tmp)?;
    let buf = row.buf(q, tmp);
    let Some(f) = val_real_whole(x, buf) else {
        return Ok(Val::Null);
    };
    if f.is_nan() {
        return Ok(Val::Null);
    }
    if f > 0.0 {
        return Ok(Val::Int(1));
    }
    if f < 0.0 {
        return Ok(Val::Int(-1));
    }
    Ok(Val::Int(0))
}

#[inline]
pub fn push_repeat_byte(out: &mut Bytes, b: u8, count: u64) {
    if count == 0 {
        return;
    }
    let _ = write_spare(out, count, |w: &mut SpareWriter| w.fill(b, count));
}

pub fn eval_quote(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let x = arg_at(q, row, args, 0, tmp)?;
    if matches!(x, Val::Null) {
        return computed(b"NULL", true, tmp);
    }
    if let Val::Int(iv) = x {
        let mut sb = [0; 24];
        let n = write_i64(&mut sb, 0, iv);
        return computed(&sb[..n as usize], true, tmp);
    }
    if let Val::Real(f) = x {
        if f.is_nan() {
            return computed(b"NULL", true, tmp);
        }
        let mut out = Bytes::with_capacity(32);
        fmt_real_literal(f, &mut out);
        return computed(&out, true, tmp);
    }
    let buf = row.buf(q, tmp);
    if class_rank(x) == 3 {
        let b = val_bytes(x, buf);
        if b.is_empty() {
            return computed(b"X''", true, tmp);
        }
        if b.len() as u64 > (MAX_BUFFERED_RECORD - 3) / 2 {
            return Err(Error::ResourceLimit);
        }
        let mut out = Bytes::with_capacity((b.len() as u64 * 2 + 3) as usize);
        out.extend_from_slice("X'".as_bytes());
        push_hex_upper_bytes(b, &mut out);
        out.push(b'\'');
        return computed(&out, true, tmp);
    }
    let b = until_nul(val_bytes(x, buf));
    let n = b.len() as u64;
    if n > (MAX_BUFFERED_RECORD - 3) / 2 {
        return Err(Error::ResourceLimit);
    }
    let first = find_byte(b, 0, n, 39);
    if first == n {
        if n <= 62 {
            let mut sb = [39; 64];
            let mut i: u64 = 0;
            while i < n {
                sb[(i + 1) as usize] = b[i as usize];
                i += 1;
            }
            return computed(&sb[..(n + 2) as usize], true, tmp);
        }
        let mut out = Bytes::with_capacity((n + 2) as usize);
        out.push(b'\'');
        out.extend_from_slice(b);
        out.push(b'\'');
        return computed(&out, true, tmp);
    }
    let mut out = Bytes::with_capacity((n + 3) as usize);
    out.push(b'\'');
    let mut at: u64 = 0;
    let mut hit = first;
    loop {
        if hit > at {
            out.extend_from_slice(&b[at as usize..hit as usize]);
        }
        if hit >= n {
            break;
        }
        out.extend_from_slice("''".as_bytes());
        at = hit + 1;
        hit = find_byte(b, at, n, 39);
    }
    out.push(b'\'');
    computed(&out, true, tmp)
}
