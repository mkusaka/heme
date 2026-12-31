//! `std.enc`: generated operations plus the strict string decoders. Blood
//! uses compiler-only spare-slot intrinsics here; use Str::push_with instead.
use crate::Str;
pub use crate::made::enc::*;

// genrt emits the one-shot helpers only for its own tests. Downstream
// programs need the same public std.enc interface in normal builds too.
// Reuse the production encoder, including its inline/heap split at 11 bytes.
#[cfg(not(test))]
#[inline]
pub fn hex_str_in(bytes: &[u8], case: Case) -> Str {
    let mut out = Str::new();
    push_hex_in(&mut out, bytes, bytes.len() as u64, case);
    out
}

/// Encode a full byte slice as lowercase hex, like std.enc.hex_str.
#[cfg(not(test))]
#[inline]
pub fn hex_str(bytes: &[u8]) -> Str {
    hex_str_in(bytes, Case::Lower)
}

fn bad(at: usize) -> Malformed {
    Malformed { at: at as u64 }
}

fn byte(src: &[u8], i: usize) -> Result<u8, Malformed> {
    if src[i] != b'%' {
        return Ok(src[i]);
    }
    let tail = src[i..].get(..3).ok_or_else(|| bad(i))?;
    let hi = HEX_VALUES[tail[1] as usize];
    let lo = HEX_VALUES[tail[2] as usize];
    if (hi | lo) >= 16 {
        return Err(bad(i));
    }
    Ok((hi << 4) | lo)
}

// On truncation Blood reports the *lead escape*, not the end of the
// string. A malformed or out-of-range continuation has its own offset.
fn escape(src: &[u8], start: usize, slot: &mut [u8]) -> Result<(usize, usize), Malformed> {
    let lead = byte(src, start)?;
    slot[0] = lead;
    let mut i = start + 3;
    let (width, mut lo, mut hi) = match lead {
        0..=0x7f => return Ok((i, 1)),
        0xc2..=0xdf => (2, 0x80, 0xbf),
        0xe0 => (3, 0xa0, 0xbf),
        0xed => (3, 0x80, 0x9f),
        0xe1..=0xec | 0xee..=0xef => (3, 0x80, 0xbf),
        0xf0 => (4, 0x90, 0xbf),
        0xf4 => (4, 0x80, 0x8f),
        0xf1..=0xf3 => (4, 0x80, 0xbf),
        _ => return Err(bad(start)),
    };
    // Do not slice to the full width up front: an incomplete escape must
    // report its source offset before requiring space for its continuation.
    let mut continuation_slots = slot.iter_mut().skip(1);
    for _ in 1..width {
        if i == src.len() {
            return Err(bad(start));
        }
        let b = byte(src, i)?;
        if !(lo..=hi).contains(&b) {
            return Err(bad(i));
        }
        *continuation_slots.next().expect("decoder output capacity") = b;
        i += if src[i] == b'%' { 3 } else { 1 };
        lo = 0x80;
        hi = 0xbf;
    }
    Ok((i, width))
}

fn decode_into(src: &[u8], hit: usize, form: bool, dst: &mut [u8]) -> Result<usize, Malformed> {
    dst[..hit].copy_from_slice(&src[..hit]);
    let (mut i, mut at) = (hit, hit);
    while i < src.len() {
        if src[i] == b'%' {
            let (next, n) = escape(src, i, &mut dst[at..])?;
            i = next;
            at += n;
        } else {
            dst[at] = if form && src[i] == b'+' { b' ' } else { src[i] };
            i += 1;
            at += 1;
        }
    }
    Ok(at)
}

fn append(text: &mut Str, s: &str, form: bool) -> Result<(), Malformed> {
    let src = s.as_bytes();
    let n = src.len() as u64;
    let hit = if form {
        crate::bytes::find_byte2(src, 0, n, b'%', b'+')
    } else {
        crate::bytes::find_byte(src, 0, n, b'%')
    } as usize;
    if hit == src.len() {
        text.push_str(s);
    } else if n <= 64 {
        let mut tmp = [0; 64];
        let written = decode_into(src, hit, form, &mut tmp)?;
        text.push_str(std::str::from_utf8(&tmp[..written]).expect("validated UTF-8"));
    } else {
        if hit == 0 && src[0] == b'%' {
            // Fail an invalid initial escape before reserving space.
            escape(src, 0, &mut [0; 4])?;
        }
        let mut result = Ok(());
        // More than 64 spare bytes never fit inline. A failure commits zero.
        let reserved = text.push_with(n, |dst| match decode_into(src, hit, form, dst) {
            Ok(written) => written as u64,
            Err(error) => {
                result = Err(error);
                0
            }
        });
        assert!(reserved);
        return result;
    }
    Ok(())
}

/// Decode strict UTF-8 percent-encoded text and append it atomically.
pub fn push_percent_decode(text: &mut Str, s: &str) -> Result<(), Malformed> {
    append(text, s, false)
}

/// As `push_percent_decode`, mapping literal plus signs to spaces.
pub fn push_percent_decode_form(text: &mut Str, s: &str) -> Result<(), Malformed> {
    append(text, s, true)
}
