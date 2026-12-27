//! JSON strings as Blood's `std.json` writes them. Translated from `std/json/emit.blood`.
use super::Bytes;
use super::bytes::{BytesExt, load_u32_le, load_u64_le};
use super::text::{SpareWriter, write_spare};
use heme_simd::{M8x16, M8x32, U8x16, U8x32};

/// Short-escape second byte for ASCII control bytes `0x00..0x1f` (`\b`, `\t`, `\n`, `\f`, `\r`),
/// or `0` when `\u00XX` is required.
const ESC_SHORT: [u8; 32] = [
    0, 0, 0, 0, 0, 0, 0, 0, b'b', b't', b'n', 0, b'f', b'r', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0,
];

#[inline(always)]
fn needs_json_escape(c: u8) -> bool {
    c < b' ' || c == b'"' || c == b'\\'
}

/// SWAR escape mask (`"`, `\`, `< 0x20`), ignoring `0x7f` and UTF-8 bytes `>= 0x80` via `& ~w`.
#[inline]
fn swar_esc(w: u64) -> u64 {
    (((w ^ 0x2222_2222_2222_2222).wrapping_sub(0x0101_0101_0101_0101)
        | (w ^ 0x5c5c_5c5c_5c5c_5c5c).wrapping_sub(0x0101_0101_0101_0101)
        | w.wrapping_sub(0x2020_2020_2020_2020))
        & !w)
        & 0x8080_8080_8080_8080
}

#[inline]
fn swar_esc32(w: u32) -> u32 {
    (((w ^ 0x2222_2222).wrapping_sub(0x0101_0101)
        | (w ^ 0x5c5c_5c5c).wrapping_sub(0x0101_0101)
        | w.wrapping_sub(0x2020_2020))
        & !w)
        & 0x8080_8080
}

/// The lanes of `x` a JSON string escapes (`"`, `\`, `< 0x20`).
#[inline(always)]
fn esc_lanes16(x: U8x16) -> M8x16 {
    x.lt(U8x16::splat(32)) | x.eq(U8x16::splat(34)) | x.eq(U8x16::splat(92))
}

/// [[std.json.find_escape]] past its inline case: `bytes.len - from > 16`.
fn find_escape_wide(bytes: &[u8], from: u64) -> u64 {
    let n: u64 = bytes.len() as u64;
    let mut at: u64 = from;
    if n.wrapping_sub(at) <= 32 {
        let m0: u32 = esc_lanes16(U8x16::load(bytes, at as usize)).bitmask();
        if m0 != 0 {
            return at.wrapping_add(m0.trailing_zeros() as u32 as u64);
        }
        let m1: u32 = esc_lanes16(U8x16::load(bytes, n.wrapping_sub(16) as usize)).bitmask();
        if m1 != 0 {
            return n
                .wrapping_sub(16)
                .wrapping_add(m1.trailing_zeros() as u32 as u64);
        }
        return n;
    }
    let v32: U8x32 = U8x32::splat(32);
    let vq: U8x32 = U8x32::splat(34);
    let vb: U8x32 = U8x32::splat(92);
    let x0: U8x32 = U8x32::load(bytes, at as usize);
    let m0: u32 = (x0.lt(v32) | x0.eq(vq) | x0.eq(vb)).bitmask();
    if m0 != 0 {
        return at.wrapping_add(m0.trailing_zeros() as u32 as u64);
    }
    at = at.wrapping_add(32);
    if n >= 128 {
        let lim128: u64 = n.wrapping_sub(128);
        while at <= lim128 {
            let x0: U8x32 = U8x32::load(bytes, at as usize);
            let x1: U8x32 = U8x32::load(bytes, at.wrapping_add(32) as usize);
            let x2: U8x32 = U8x32::load(bytes, at.wrapping_add(64) as usize);
            let x3: U8x32 = U8x32::load(bytes, at.wrapping_add(96) as usize);
            let h0: M8x32 = x0.lt(v32) | x0.eq(vq) | x0.eq(vb);
            let h1: M8x32 = x1.lt(v32) | x1.eq(vq) | x1.eq(vb);
            let h2: M8x32 = x2.lt(v32) | x2.eq(vq) | x2.eq(vb);
            let h3: M8x32 = x3.lt(v32) | x3.eq(vq) | x3.eq(vb);
            // The 32-byte loop below places the hit: merging four lane masks here costs far more.
            if ((h0 | h1) | (h2 | h3)).bitmask() != 0 {
                break;
            }
            at = at.wrapping_add(128);
        }
    }
    let lim32: u64 = n.wrapping_sub(32);
    while at <= lim32 {
        let x: U8x32 = U8x32::load(bytes, at as usize);
        let pm: u32 = (x.lt(v32) | x.eq(vq) | x.eq(vb)).bitmask();
        if pm != 0 {
            return at.wrapping_add((pm as u64).trailing_zeros() as u64);
        }
        at = at.wrapping_add(32);
    }
    if at < n {
        let x: U8x32 = U8x32::load(bytes, lim32 as usize);
        let pm: u32 = (x.lt(v32) | x.eq(vq) | x.eq(vb)).bitmask();
        if pm != 0 {
            return lim32.wrapping_add((pm as u64).trailing_zeros() as u64);
        }
    }
    n
}

/// First offset in `bytes[from..bytes.len]` that requires RFC 8259 JSON string escaping
/// (`0x00..0x1f`, `"`, or `\`), or `bytes.len` when none does. Leaves `0x7f` (DEL) and UTF-8
/// bytes `>= 0x80` unescaped. Handles `<= 16` B slices inline via overlapping SWAR and delegates
/// longer runs to `u8x16` / 128-byte `u8x32` SIMD scanning.
#[inline]
fn find_escape(bytes: &[u8], from: u64) -> u64 {
    let n: u64 = bytes.len() as u64;
    if from >= n {
        return n;
    }
    let rem: u64 = n.wrapping_sub(from);
    if rem <= 16 {
        if rem >= 8 {
            let h0: u64 = swar_esc(load_u64_le(bytes, from));
            if h0 != 0 {
                return from.wrapping_add(h0.trailing_zeros() as u64 >> 3);
            }
            let h1: u64 = swar_esc(load_u64_le(bytes, n.wrapping_sub(8)));
            if h1 != 0 {
                return n
                    .wrapping_sub(8)
                    .wrapping_add(h1.trailing_zeros() as u64 >> 3);
            }
            return n;
        }
        if rem >= 4 {
            let h0: u32 = swar_esc32(load_u32_le(bytes, from));
            if h0 != 0 {
                return from.wrapping_add((h0.trailing_zeros() as u32 >> 3) as u64);
            }
            let h1: u32 = swar_esc32(load_u32_le(bytes, n.wrapping_sub(4)));
            if h1 != 0 {
                return n
                    .wrapping_sub(4)
                    .wrapping_add((h1.trailing_zeros() as u32 >> 3) as u64);
            }
            return n;
        }
        if needs_json_escape(bytes[from as usize]) {
            return from;
        }
        if rem >= 2 && needs_json_escape(bytes[from.wrapping_add(1) as usize]) {
            return from.wrapping_add(1);
        }
        if rem == 3 && needs_json_escape(bytes[from.wrapping_add(2) as usize]) {
            return from.wrapping_add(2);
        }
        return n;
    }
    find_escape_wide(bytes, from)
}

/// Whether `bytes[0..n]` (`n <= 32`) contains no byte requiring mandatory JSON escaping.
#[inline(always)]
fn is_plain_json_short(bytes: &[u8], n: u64) -> bool {
    if n > 16 {
        (esc_lanes16(U8x16::load(bytes, 0))
            | esc_lanes16(U8x16::load(bytes, n.wrapping_sub(16) as usize)))
        .bitmask()
            == 0
    } else if n >= 8 {
        (swar_esc(load_u64_le(bytes, 0)) | swar_esc(load_u64_le(bytes, n.wrapping_sub(8)))) == 0
    } else if n >= 4 {
        (swar_esc32(load_u32_le(bytes, 0)) | swar_esc32(load_u32_le(bytes, n.wrapping_sub(4)))) == 0
    } else if n == 0 {
        true
    } else {
        !needs_json_escape(bytes[0])
            && !needs_json_escape(bytes[(n >> 1) as usize])
            && !needs_json_escape(bytes[n.wrapping_sub(1) as usize])
    }
}

#[inline]
fn escaped_byte_len(c: u8) -> u64 {
    if c >= b' ' || ESC_SHORT[c as u64 as usize] != 0 {
        2
    } else {
        6
    }
}

/// Encoded byte length of `src[from..]` (excluding surrounding quotes).
fn str_encoded_tail_len(src: &[u8], from: u64) -> u64 {
    let n: u64 = src.len() as u64;
    let mut pos: u64 = from;
    let mut total: u64 = 0;
    while pos < n {
        while pos < n && needs_json_escape(src[pos as usize]) {
            total = total.wrapping_add(escaped_byte_len(src[pos as usize]));
            pos = pos.wrapping_add(1);
        }
        if pos >= n {
            break;
        }
        let esc: u64 = find_escape(src, pos);
        total = total.wrapping_add(esc.wrapping_sub(pos));
        pos = esc;
    }
    total
}

/// [[std.json.bytes_encoded_len]] for what its inline case leaves: more than 32 B, or an escape.
fn bytes_encoded_len_slow(bytes: &[u8]) -> u64 {
    let esc0: u64 = find_escape(bytes, 0);
    if esc0 == bytes.len() as u64 {
        (bytes.len() as u64).wrapping_add(2)
    } else {
        2u64.wrapping_add(esc0)
            .wrapping_add(str_encoded_tail_len(bytes, esc0))
    }
}

/// How many bytes valid UTF-8 `bytes` takes as a JSON string (`put_str_bytes`), without writing.
#[inline(always)]
pub fn bytes_encoded_len(bytes: &[u8]) -> u64 {
    if bytes.len() <= 32 && is_plain_json_short(bytes, bytes.len() as u64) {
        (bytes.len() as u64).wrapping_add(2)
    } else {
        bytes_encoded_len_slow(bytes)
    }
}

#[inline(always)]
fn spare_push_escape_byte(w: &mut SpareWriter<'_>, c: u8) {
    let short: u8 = if c < b' ' { ESC_SHORT[c as usize] } else { c };
    if short != 0 {
        w.push(b'\\');
        w.push(short);
    } else {
        w.push(b'\\');
        w.push(b'u');
        w.push(b'0');
        w.push(b'0');
        w.push(b'0' | (c >> 4));
        w.push(b"0123456789abcdef"[(c & 15) as usize]);
    }
}

fn spare_write_str_bytes_escaped(w: &mut SpareWriter<'_>, bytes: &[u8], esc0: u64) {
    let n = bytes.len() as u64;
    w.push(b'"');
    if esc0 > 0 {
        w.push_bytes(&bytes[..esc0 as usize]);
    }
    spare_push_escape_byte(w, bytes[esc0 as usize]);
    let mut i = esc0.wrapping_add(1);
    while i < n {
        while i < n && needs_json_escape(bytes[i as usize]) {
            spare_push_escape_byte(w, bytes[i as usize]);
            i = i.wrapping_add(1);
        }
        if i >= n {
            break;
        }
        let esc = find_escape(bytes, i);
        w.push_bytes(&bytes[i as usize..esc as usize]);
        if esc >= n {
            break;
        }
        spare_push_escape_byte(w, bytes[esc as usize]);
        i = esc.wrapping_add(1);
    }
    w.push(b'"');
}

fn push_str_bytes_escaped(out: &mut Bytes, bytes: &[u8], esc0: u64) {
    let need = 2 + esc0 + str_encoded_tail_len(bytes, esc0);
    write_spare(out, need, |w| spare_write_str_bytes_escaped(w, bytes, esc0));
}

/// Appends valid UTF-8 `bytes` as a quoted RFC 8259 JSON string (`"..."`) into `out`, using
/// inline short-string scanning, 128-byte SIMD [`find_escape`], and [`SpareWriter`] writes.
#[inline]
pub fn push_str_bytes(out: &mut Bytes, bytes: &[u8]) {
    let n = bytes.len() as u64;
    if n <= 16 && is_plain_json_short(bytes, n) {
        if n == 2 {
            out.push_bytes(&[b'"', bytes[0], bytes[1], b'"']);
            return;
        }
        if n == 0 {
            out.push_bytes(b"\"\"");
            return;
        }
        write_spare(out, n + 2, |w| {
            w.push(b'"');
            w.push_bytes(bytes);
            w.push(b'"');
        });
        return;
    }
    let esc0 = find_escape(bytes, 0);
    if esc0 == n {
        write_spare(out, n + 2, |w| {
            w.push(b'"');
            if n > 0 {
                w.push_bytes(bytes);
            }
            w.push(b'"');
        });
        return;
    }
    push_str_bytes_escaped(out, bytes, esc0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule of RFC 8259 and Blood, byte by byte.
    fn slow(b: &[u8]) -> Vec<u8> {
        let mut out = vec![b'"'];
        for &c in b {
            match c {
                b'"' | b'\\' => out.extend([b'\\', c]),
                8 => out.extend(b"\\b"),
                9 => out.extend(b"\\t"),
                10 => out.extend(b"\\n"),
                12 => out.extend(b"\\f"),
                13 => out.extend(b"\\r"),
                0..32 => out.extend(format!("\\u{c:04x}").bytes()),
                _ => out.push(c),
            }
        }
        out.push(b'"');
        out
    }

    fn same(b: &[u8]) {
        let want = slow(b);
        for before in [&b""[..], b"x"] {
            let mut out = before.to_vec();
            push_str_bytes(&mut out, b);
            assert_eq!(&out[before.len()..], want, "{b:?}");
        }
        assert_eq!(bytes_encoded_len(b), want.len() as u64, "{b:?}");
    }

    #[test]
    fn every_byte_is_written_as_the_rule_says_at_every_place() {
        for c in 0..=255 {
            for n in [1, 2, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 65] {
                for at in 0..n {
                    let mut b = vec![b'a'; n];
                    b[at] = c;
                    same(&b);
                }
            }
        }
    }

    #[test]
    fn two_escapes_at_any_distance_are_both_found() {
        for n in (0..70).chain([127, 128, 129, 159, 160, 161, 255, 256, 257, 300]) {
            let plain: Vec<u8> = "\u{434}\u{7f}z\u{6771} ".bytes().cycle().take(n).collect();
            same(&plain);
            for i in 0..n {
                for j in [i, i + 1, i + 2, i + 7, i + 16, i + 31, i + 33, n - 1] {
                    let mut b = plain.clone();
                    b[i] = b'\n';
                    if j < n {
                        b[j] = 0x1f;
                    }
                    same(&b);
                }
            }
        }
    }
}
