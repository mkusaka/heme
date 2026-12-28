//! `pkg/toml/json.blood`.
use crate::*;

pub fn encode_json(v: &Value, tagged: bool) -> Str {
    let mut out: Bytes = Bytes::new();
    encode_json_into(v, tagged, &mut out);
    rt::bytes_into_str(out).unwrap_or_default()
}

/// Append one JSON value without a newline, leaving the caller's prefix intact.
pub fn encode_json_into(v: &Value, tagged: bool, out: &mut Bytes) {
    let est: u64 = json_encoded_len(v, tagged, false);
    let cap: u64 = est + (est >> 3u64) + 64;
    let saved: u64 = out.len() as u64;
    let mut ok: bool = false;
    let _ = write_spare(out, cap, |w: &mut SpareWriter| {
        ok = json_write_fast(v, tagged, w);
    });
    if ok {
        return;
    }
    out.truncate(saved as usize);
    let exact: u64 = json_encoded_len(v, tagged, true);
    let _ = write_spare(out, exact, |w: &mut SpareWriter| {
        ok = json_write_fast(v, tagged, w);
    });
    if ok {
        return;
    }
    out.truncate(saved as usize);
    let mut cursor = JsonCursor::new(tagged);
    let _ = cursor.fill_slow(v, u64::MAX, out);
}

/// Resume serialization of the same immutable value after flushing `out`.
/// Only interrupted containers need stack entries, in innermost-first order.
#[derive(Clone, Debug)]
pub struct JsonCursor {
    pub(crate) tagged: bool,
    pub(crate) path: Vec<u64>,
}

impl JsonCursor {
    pub fn new(tagged: bool) -> JsonCursor {
        JsonCursor {
            tagged,
            path: Vec::new(),
        }
    }
}

impl JsonCursor {
    /// Append complete tokens until the next member would start at or beyond
    /// `threshold` bytes. Returns true when done. Pass a positive threshold and
    /// clear `out` between calls; a single scalar or key may exceed the threshold.
    pub fn fill(&mut self, v: &Value, threshold: u64, out: &mut Bytes) -> bool {
        if threshold == u64::MAX && self.path.is_empty() {
            encode_json_into(v, self.tagged, out);
            return true;
        }
        let tagged: bool = self.tagged;
        loop {
            let cur: u64 = out.len() as u64;
            let chunk: u64 = if threshold > cur {
                let want: u64 = threshold - cur;
                if want < 262144 { want + 512 } else { 262656 }
            } else {
                256
            };
            // status: 0 = finished whole value, 1 = hit threshold, 2 = need more spare
            let mut status: u8 = 0;
            let mut need: u64 = 0;
            let _ = write_spare(out, chunk, |w: &mut SpareWriter| {
                status = json_cursor_spare(self, v, tagged, threshold, w, &mut need);
            });
            if status == 0 {
                return true;
            }
            if status == 1 {
                return false;
            }
            // Retry the pending step with exactly the space it reported needing; the first spare
            // window may simply have been narrowed by earlier tokens in the same call.
            if need > 0 {
                let _ = write_spare(out, need, |w: &mut SpareWriter| {
                    status = json_cursor_spare(self, v, tagged, threshold, w, &mut need);
                });
                if status == 0 {
                    return true;
                }
                if status == 1 {
                    return false;
                }
            }
            // Fallback if a single step still couldn't fit (e.g. heavily escaped huge string).
            return self.fill_slow(v, threshold, out);
        }
    }
}

#[inline(always)]
pub(crate) fn swar_has_json_esc(x: u64) -> bool {
    let hi: u64 = 0x8080_8080_8080_8080;
    let lt32: u64 = x.wrapping_sub(0x2020_2020_2020_2020) & (x ^ 0xffff_ffff_ffff_ffff) & hi;
    let q: u64 = x ^ 0x2222_2222_2222_2222;
    let eq_q: u64 = q.wrapping_sub(0x0101_0101_0101_0101) & (q ^ 0xffff_ffff_ffff_ffff) & hi;
    let b: u64 = x ^ 0x5c5c_5c5c_5c5c_5c5c;
    let eq_b: u64 = b.wrapping_sub(0x0101_0101_0101_0101) & (b ^ 0xffff_ffff_ffff_ffff) & hi;
    (lt32 | eq_q | eq_b) != 0
}

#[inline(always)]
pub(crate) fn json_esc_free(bytes: &[u8]) -> bool {
    let n: u64 = bytes.len() as u64;
    if n < 8 {
        let mut i: u64 = 0;
        while i < n {
            let c: u8 = bytes[i as usize];
            if c < 32 || c == b'"' || c == b'\\' {
                return false;
            }
            i = i.wrapping_add(1);
        }
        return true;
    }
    if n <= 16 {
        return !swar_has_json_esc(load_u64_le(bytes, 0))
            && !swar_has_json_esc(load_u64_le(bytes, n.wrapping_sub(8)));
    }
    if n <= 32 {
        let v0: U8x16 = U8x16::load(bytes, 0);
        let v1: U8x16 = U8x16::load(bytes, n.wrapping_sub(16) as usize);
        let h0: M8x16 =
            v0.lt(U8x16::splat(32u8)) | v0.eq(U8x16::splat(34u8)) | v0.eq(U8x16::splat(92u8));
        let h1: M8x16 =
            v1.lt(U8x16::splat(32u8)) | v1.eq(U8x16::splat(34u8)) | v1.eq(U8x16::splat(92u8));
        return !(h0 | h1).any();
    }
    if n <= 64 {
        let v0: U8x32 = U8x32::load(bytes, 0);
        let v1: U8x32 = U8x32::load(bytes, n.wrapping_sub(32) as usize);
        let h0: M8x32 =
            v0.lt(U8x32::splat(32u8)) | v0.eq(U8x32::splat(34u8)) | v0.eq(U8x32::splat(92u8));
        let h1: M8x32 =
            v1.lt(U8x32::splat(32u8)) | v1.eq(U8x32::splat(34u8)) | v1.eq(U8x32::splat(92u8));
        return !(h0 | h1).any();
    }
    rt::json::find_escape(bytes, 0) == n
}

#[inline(always)]
pub(crate) fn write_json_str_spare(w: &mut SpareWriter, bytes: &[u8]) -> bool {
    let n: u64 = bytes.len() as u64;
    if n <= 64 && json_esc_free(bytes) {
        if w.remaining() < n.wrapping_add(2) {
            return false;
        }
        w.push(b'"');
        w.push_bytes(bytes);
        w.push(b'"');
        return true;
    }
    rt::json::try_push_str_bytes_spare(w, bytes)
}

#[inline(always)]
pub(crate) fn write_tagged_str_spare(w: &mut SpareWriter, prefix: &[u8], val: &[u8]) -> bool {
    if w.remaining()
        < (prefix.len() as u64)
            .wrapping_add(val.len() as u64)
            .wrapping_add(3)
    {
        return false;
    }
    w.push_bytes(prefix);
    if !write_json_str_spare(w, val) {
        return false;
    }
    if w.remaining() < 1 {
        return false;
    }
    w.push(b'}');
    true
}

#[inline]
pub(crate) fn write_scalar_spare(w: &mut SpareWriter, v: &Value, tagged: bool) -> bool {
    match v {
        Value::Str(s) => {
            if tagged {
                write_tagged_str_spare(w, b"{\"type\":\"string\",\"value\":", s.as_bytes())
            } else {
                write_json_str_spare(w, s.as_bytes())
            }
        }
        Value::Int(n) => {
            let mut ibuf: [u8; 24] = [0u8; 24];
            let k: u64 = rt::text::write_i64(&mut ibuf, 0, *n);
            if tagged {
                if w.remaining() < k.wrapping_add(29) {
                    return false;
                }
                w.push_bytes(b"{\"type\":\"integer\",\"value\":\"");
                w.push_bytes(&ibuf[..k as usize]);
                w.push_bytes(b"\"}");
                true
            } else {
                if w.remaining() < k {
                    return false;
                }
                w.push_bytes(&ibuf[..k as usize]);
                true
            }
        }
        Value::Float(x) => match nonfinite_text(*x) {
            Some(label) => {
                if tagged {
                    write_tagged_str_spare(w, b"{\"type\":\"float\",\"value\":", label.as_bytes())
                } else {
                    if w.remaining() < (label.len() as u64).wrapping_add(2) {
                        return false;
                    }
                    w.push_bytes(b"\"");
                    w.push_bytes(label.as_bytes());
                    w.push_bytes(b"\"");
                    true
                }
            }
            None => {
                let mut fbuf: Str = Str::new();
                rt::text::push_f64_shortest(&mut fbuf, *x);
                let fb = fbuf.as_bytes();
                if tagged {
                    if w.remaining() < (fb.len() as u64).wrapping_add(27) {
                        return false;
                    }
                    w.push_bytes(b"{\"type\":\"float\",\"value\":\"");
                    w.push_bytes(fb);
                    w.push_bytes(b"\"}");
                    true
                } else {
                    if w.remaining() < fb.len() as u64 {
                        return false;
                    }
                    w.push_bytes(fb);
                    true
                }
            }
        },
        Value::Bool(b) => {
            if tagged {
                let lit: &[u8] = if *b {
                    &b"{\"type\":\"bool\",\"value\":\"true\"}"[..]
                } else {
                    &b"{\"type\":\"bool\",\"value\":\"false\"}"[..]
                };
                if w.remaining() < lit.len() as u64 {
                    return false;
                }
                w.push_bytes(lit);
                true
            } else if *b {
                if w.remaining() < 4 {
                    return false;
                }
                w.push_bytes(b"true");
                true
            } else {
                if w.remaining() < 5 {
                    return false;
                }
                w.push_bytes(b"false");
                true
            }
        }
        Value::DateTime { raw, kind } => {
            if tagged {
                let prefix: &[u8] = match *kind {
                    DateKind::OffsetDateTime => &b"{\"type\":\"datetime\",\"value\":"[..],
                    DateKind::LocalDateTime => &b"{\"type\":\"datetime-local\",\"value\":"[..],
                    DateKind::LocalDate => &b"{\"type\":\"date-local\",\"value\":"[..],
                    DateKind::LocalTime => &b"{\"type\":\"time-local\",\"value\":"[..],
                };
                write_tagged_str_spare(w, prefix, raw.as_bytes())
            } else {
                write_json_str_spare(w, raw.as_bytes())
            }
        }
        Value::Array(..) | Value::Table(..) => true,
    }
}

#[inline(always)]
pub(crate) fn json_val_len(v: &Value, tagged: bool, exact: bool) -> u64 {
    match v {
        Value::Str(s) => u64::wrapping_add(
            (if exact {
                rt::json::bytes_encoded_len(s.as_bytes())
            } else {
                (s.len() as u64).wrapping_add(2)
            }),
            (if tagged { 28 } else { 0 }),
        )
        .wrapping_add((if tagged && exact { 2 } else { 0 })),
        Value::Int(..) => {
            if tagged {
                if exact { 52 } else { 50 }
            } else if exact {
                22
            } else {
                21
            }
        }
        Value::Float(..) => {
            if tagged {
                if exact { 58 } else { 56 }
            } else if exact {
                30
            } else {
                28
            }
        }
        Value::Bool(..) => {
            if tagged {
                if exact { 34 } else { 33 }
            } else if exact {
                6
            } else {
                5
            }
        }
        Value::DateTime { raw, .. } => u64::wrapping_add(
            (if exact {
                rt::json::bytes_encoded_len(raw.as_bytes())
            } else {
                (raw.len() as u64).wrapping_add(2)
            }),
            (if tagged { 34 } else { 0 }),
        )
        .wrapping_add((if tagged && exact { 2 } else { 0 })),
        _ => json_encoded_len(v, tagged, exact),
    }
}

pub(crate) fn json_encoded_len(v: &Value, tagged: bool, exact: bool) -> u64 {
    match v {
        Value::Array(items) => {
            let n: u64 = items.len() as u64;
            let mut total: u64 = 2u64.wrapping_add(n);
            let mut i: u64 = 0;
            while i < n {
                total = total.wrapping_add(json_val_len(&items[i as usize], tagged, exact));
                i = i.wrapping_add(1);
            }
            total
        }
        Value::Table(entries) => {
            let n: u64 = entries.len() as u64;
            let mut total: u64 = 2u64.wrapping_add(n.wrapping_mul((if exact { 2 } else { 4 })));
            let mut i: u64 = 0;
            while i < n {
                let klen: u64 = if exact {
                    rt::json::bytes_encoded_len(entries[i as usize].key.as_bytes())
                } else {
                    entries[i as usize].key.len() as u64
                };
                total = total.wrapping_add(klen.wrapping_add(json_val_len(
                    &entries[i as usize].value,
                    tagged,
                    exact,
                )));
                i = i.wrapping_add(1);
            }
            total
        }
        _ => json_val_len(v, tagged, exact),
    }
}

pub(crate) fn json_write_fast(v: &Value, tagged: bool, w: &mut SpareWriter) -> bool {
    match v {
        Value::Array(items) => {
            if w.remaining() < 2 {
                return false;
            }
            w.push(b'[');
            let n: u64 = items.len() as u64;
            let mut i: u64 = 0;
            while i < n {
                if i > 0 {
                    if w.remaining() < 1 {
                        return false;
                    }
                    w.push(b',');
                }
                if !tagged && let Value::Str(s) = &items[i as usize] {
                    if !write_json_str_spare(w, s.as_bytes()) {
                        return false;
                    }
                } else if !json_write_fast(&items[i as usize], tagged, w) {
                    return false;
                }
                i = i.wrapping_add(1);
            }
            if w.remaining() < 1 {
                return false;
            }
            w.push(b']');
            true
        }
        Value::Table(entries) => {
            if w.remaining() < 2 {
                return false;
            }
            w.push(b'{');
            let n: u64 = entries.len() as u64;
            let mut i: u64 = 0;
            while i < n {
                let kb = entries[i as usize].key.as_bytes();
                if kb.len() <= 64 && json_esc_free(kb) {
                    if w.remaining() < (kb.len() as u64).wrapping_add(4) {
                        return false;
                    }
                    if i > 0 {
                        w.push(b',');
                    }
                    w.push(b'"');
                    w.push_bytes(kb);
                    w.push(b'"');
                    w.push(b':');
                } else {
                    if (i > 0
                        && (w.remaining() < 1 || {
                            w.push(b',');
                            false
                        }))
                        || !rt::json::try_push_str_bytes_spare(w, kb)
                        || w.remaining() < 1
                    {
                        return false;
                    }
                    w.push(b':');
                }
                match &entries[i as usize].value {
                    Value::Str(s) => {
                        if !tagged {
                            if !write_json_str_spare(w, s.as_bytes()) {
                                return false;
                            }
                        } else if !write_tagged_str_spare(w, TAG_STR_PFX, s.as_bytes()) {
                            return false;
                        }
                    }
                    Value::Array(..) | Value::Table(..) => {
                        if !json_write_fast(&entries[i as usize].value, tagged, w) {
                            return false;
                        }
                    }
                    _ => {
                        if !write_scalar_spare(w, &entries[i as usize].value, tagged) {
                            return false;
                        }
                    }
                }
                i = i.wrapping_add(1);
            }
            if w.remaining() < 1 {
                return false;
            }
            w.push(b'}');
            true
        }
        _ => write_scalar_spare(w, v, tagged),
    }
}

pub(crate) fn json_str_need(s: &[u8]) -> u64 {
    if json_esc_free(s) {
        s.len() as u64 + 2
    } else {
        rt::json::bytes_encoded_len(s)
    }
}

pub(crate) fn json_scalar_need(v: &Value, tagged: bool) -> u64 {
    match v {
        Value::Str(s) => json_str_need(s.as_bytes()) + (if tagged { 28 } else { 0 }),
        Value::Int(..) => {
            if tagged {
                52
            } else {
                22
            }
        }
        Value::Float(..) => {
            if tagged {
                58
            } else {
                30
            }
        }
        Value::Bool(..) => {
            if tagged {
                34
            } else {
                6
            }
        }
        Value::DateTime { raw, .. } => {
            json_str_need(raw.as_bytes()) + (if tagged { 36 } else { 0 })
        }
        Value::Array(..) | Value::Table(..) => 0,
    }
}

/// Returns: 0 = done, 1 = paused at threshold, 2 = paused because `w.remaining()` was too small.
pub(crate) fn json_cursor_spare(
    c: &mut JsonCursor,
    v: &Value,
    tagged: bool,
    threshold: u64,
    w: &mut SpareWriter,
    need: &mut u64,
) -> u8 {
    match v {
        Value::Array(items) => {
            let start: u64 = if !c.path.is_empty() {
                c.path.pop().ok_or(NotFound {}).unwrap_or(0)
            } else {
                if w.remaining() < 1 {
                    *need = 64;
                    return 2;
                }
                w.push(b'[');
                0
            };
            let n: u64 = items.len() as u64;
            let mut i: u64 = start;
            while i < n {
                if c.path.is_empty() && i > 0 {
                    // Check room for comma + first token (at least 1 byte for container, full need for scalar).
                    let sn: u64 = json_scalar_need(&items[i as usize], tagged);
                    let req: u64 = 1u64.wrapping_add((if sn > 0 { sn } else { 1 }));
                    if w.remaining() < req {
                        *need = req;
                        c.path.push_grown(i);
                        return 2;
                    }
                    w.push(b',');
                }
                let rc: u8 = json_cursor_spare(c, &items[i as usize], tagged, threshold, w, need);
                if rc != 0 {
                    c.path.push_grown(i);
                    return rc;
                }
                if w.total_len() >= threshold {
                    c.path.push_grown(i.wrapping_add(1));
                    return 1;
                }
                i = i.wrapping_add(1);
            }
            if w.remaining() < 1 {
                *need = 1;
                c.path.push_grown(n);
                return 2;
            }
            w.push(b']');
            0
        }
        Value::Table(entries) => {
            let start: u64 = if !c.path.is_empty() {
                c.path.pop().ok_or(NotFound {}).unwrap_or(0)
            } else {
                if w.remaining() < 1 {
                    *need = 64;
                    return 2;
                }
                w.push(b'{');
                0
            };
            let n: u64 = entries.len() as u64;
            let mut i: u64 = start;
            while i < n {
                if c.path.is_empty() {
                    let kbytes = entries[i as usize].key.as_bytes();
                    let kn: u64 = json_str_need(kbytes);
                    let sn: u64 = json_scalar_need(&entries[i as usize].value, tagged);
                    let req: u64 = kn
                        .wrapping_add(2)
                        .wrapping_add((if sn > 0 { sn } else { 1 }));
                    if w.remaining() < req {
                        *need = req;
                        c.path.push_grown(i);
                        return 2;
                    }
                    if i > 0 {
                        w.push(b',');
                    }
                    let key_ok: bool = write_json_str_spare(w, kbytes);
                    assert!(key_ok);
                    w.push(b':');
                }
                let rc: u8 =
                    json_cursor_spare(c, &entries[i as usize].value, tagged, threshold, w, need);
                if rc != 0 {
                    c.path.push_grown(i);
                    return rc;
                }
                if w.total_len() >= threshold {
                    c.path.push_grown(i.wrapping_add(1));
                    return 1;
                }
                i = i.wrapping_add(1);
            }
            if w.remaining() < 1 {
                *need = 1;
                c.path.push_grown(n);
                return 2;
            }
            w.push(b'}');
            0
        }
        _ => {
            let req: u64 = json_scalar_need(v, tagged);
            if w.remaining() < req {
                *need = req;
                return 2;
            }
            let val_ok: bool = write_scalar_spare(w, v, tagged);
            assert!(val_ok);
            0
        }
    }
}

impl JsonCursor {
    #[cold]
    pub(crate) fn fill_slow(&mut self, v: &Value, threshold: u64, out: &mut Bytes) -> bool {
        match v {
            Value::Array(items) => {
                let start: u64 = self.path.pop().ok_or(NotFound {}).unwrap_or_else(|_| {
                    rt::push_byte(out, b'[');
                    0
                });
                for i in start..items.len() as u64 {
                    if self.path.is_empty() && i > 0 {
                        rt::push_byte(out, b',');
                    }
                    if !json_child_slow(self, &items[i as usize], i, threshold, out) {
                        return false;
                    }
                }
                rt::push_byte(out, b']');
            }
            Value::Table(entries) => {
                let start: u64 = self.path.pop().ok_or(NotFound {}).unwrap_or_else(|_| {
                    rt::push_byte(out, b'{');
                    0
                });
                for i in start..entries.len() as u64 {
                    if self.path.is_empty() {
                        if i > 0 {
                            rt::push_byte(out, b',');
                        }
                        write_json_str(out, &entries[i as usize].key);
                        rt::push_byte(out, b':');
                    }
                    if !json_child_slow(self, &entries[i as usize].value, i, threshold, out) {
                        return false;
                    }
                }
                rt::push_byte(out, b'}');
            }
            _ => write_scalar(out, v, self.tagged),
        }
        true
    }
}

/// An interrupted child has already emitted its key. Revisit it without
/// repeating the separator; otherwise resume at the following member.
#[inline]
pub(crate) fn json_child_slow(
    c: &mut JsonCursor,
    v: &Value,
    i: u64,
    threshold: u64,
    out: &mut Bytes,
) -> bool {
    if !c.fill_slow(v, threshold, out) {
        c.path.push_grown(i);
        return false;
    }
    if out.len() as u64 >= threshold {
        c.path.push_grown(i + 1);
        return false;
    }
    true
}

/// Writes a scalar `Value` in plain or `toml-test` tagged JSON (no-op on containers).
pub fn write_scalar(out: &mut Bytes, v: &Value, tagged: bool) {
    let need: u64 = json_scalar_need(v, tagged);
    if need == 0 {
        return;
    }
    let _ = write_spare(out, need, |w: &mut SpareWriter| {
        let _ = write_scalar_spare(w, v, tagged);
    });
}

#[inline]
pub(crate) fn nonfinite_text(x: f64) -> Option<Str> {
    if x.is_nan() {
        Some(Str::lit("nan"))
    } else if x == 1.0 / 0.0 {
        Some(Str::lit("inf"))
    } else if x == -1.0 / 0.0 {
        Some(Str::lit("-inf"))
    } else {
        None
    }
}

/// Quote a TOML string as JSON using the standard library's SIMD escaper.
pub fn write_json_str(out: &mut Bytes, s: &str) {
    rt::json::push_str(out, s);
}
