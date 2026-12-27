//! The check for well-formed UTF-8 of Blood's `std.bytes`. Translated from `std/bytes.blood` and `std/bytes/`.
use super::Malformed;
use super::bytes::{load_u32_le, load_u64_le};
use super::find::find_non_ascii;
use heme_simd::{U8x16, U8x32};

/// Validates that `bytes` is well-formed UTF-8 without allocating or copying, failing with
/// `Malformed { at }` at the first invalid byte (matching `std.bytes.utf8_step`).
///
/// Short pure-ASCII inputs (`<= 64` bytes) return inline via [[is_ascii_short]]. Longer or
/// non-ASCII inputs delegate to [[validate_utf8_slow]], which skips pure-ASCII prefixes via
/// [[skip_ascii_ge64]] and checks multi-byte runs with the Keiser-Lemire lookup algorithm.
#[inline]
pub fn validate_utf8(bytes: &[u8]) -> Result<(), Malformed> {
    if bytes.len() <= 64 && is_ascii_short(bytes) {
        return Ok(());
    }
    validate_utf8_slow(bytes)
}
/// Straight-line ASCII check for `bytes.len <= 64` using overlapping 32/16/8/4-byte loads and a
/// branchless 1..3-byte probe (no loops; 32-byte loads execute only on `33..=64` bytes).
#[inline(always)]
fn is_ascii_short(bytes: &[u8]) -> bool {
    let n: u64 = bytes.len() as u64;
    if n == 0 {
        return true;
    }
    if n >= 8 {
        if n <= 16 {
            let w: u64 = load_u64_le(bytes, 0) | load_u64_le(bytes, n.wrapping_sub(8));
            return (w & 0x8080_8080_8080_8080) == 0;
        }
        if n <= 32 {
            let v: U8x16 = U8x16::load(bytes, 0) | U8x16::load(bytes, n.wrapping_sub(16) as usize);
            return v.ge(U8x16::splat(128u8)).bitmask() == 0;
        }
        if n >= 32 {
            let v: U8x32 = U8x32::load(bytes, 0) | U8x32::load(bytes, n.wrapping_sub(32) as usize);
            return v.ge(U8x32::splat(128u8)).bitmask() == 0;
        }
    }
    if n >= 4 {
        let w: u32 = load_u32_le(bytes, 0) | load_u32_le(bytes, n.wrapping_sub(4));
        return (w & 0x8080_8080) == 0;
    }
    (bytes[0] | bytes[(n >> 1u64) as usize] | bytes[n.wrapping_sub(1) as usize]) < 128
}
/// Cold leaf entry for [[std.bytes.validate_utf8]]: returns without saving callee-saved state on
/// pure-ASCII inputs `> 64` bytes via [[skip_ascii_ge64]], forwarding non-ASCII inputs with their
/// already-verified ASCII prefix offset to [[validate_utf8_nonascii]].
#[cold]
fn validate_utf8_slow(bytes: &[u8]) -> Result<(), Malformed> {
    let n: u64 = bytes.len() as u64;
    let at: u64 = if n > 64 && bytes[0] < 128 {
        skip_ascii_ge64(bytes)
    } else {
        0
    };
    if at == n {
        return Ok(());
    }
    validate_utf8_nonascii(bytes, at)
}
/// Leaf ASCII prefix scanner for `bytes.len >= 64`, returning `bytes.len` when every byte is
/// ASCII or an offset `at <= first_non_ascii` (with `at == 0` or `at >= 64`).
fn skip_ascii_ge64(bytes: &[u8]) -> u64 {
    let n: u64 = bytes.len() as u64;
    if n < 64 {
        return 0;
    }
    if n <= 128 {
        let a: U8x32 = U8x32::load(bytes, 0) | U8x32::load(bytes, 32);
        let b: U8x32 = U8x32::load(bytes, n.wrapping_sub(64) as usize)
            | U8x32::load(bytes, n.wrapping_sub(32) as usize);
        if (a | b).ge(U8x32::splat(128u8)).bitmask() == 0 {
            return n;
        }
        return if a.ge(U8x32::splat(128u8)).bitmask() == 0 {
            64
        } else {
            0
        };
    }
    let mut at: u64 = 0;
    if n >= 256 {
        let lim256: u64 = n.wrapping_sub(256);
        while at <= lim256 {
            let v0: U8x32 =
                U8x32::load(bytes, at as usize) | U8x32::load(bytes, at.wrapping_add(32) as usize);
            let v1: U8x32 = U8x32::load(bytes, at.wrapping_add(64) as usize)
                | U8x32::load(bytes, at.wrapping_add(96) as usize);
            let v2: U8x32 = U8x32::load(bytes, at.wrapping_add(128) as usize)
                | U8x32::load(bytes, at.wrapping_add(160) as usize);
            let v3: U8x32 = U8x32::load(bytes, at.wrapping_add(192) as usize)
                | U8x32::load(bytes, at.wrapping_add(224) as usize);
            if ((v0 | v1) | (v2 | v3)).ge(U8x32::splat(128u8)).bitmask() != 0 {
                break;
            }
            at = at.wrapping_add(256);
        }
    }
    let lim64: u64 = n.wrapping_sub(64);
    while at <= lim64 {
        let v: U8x32 =
            U8x32::load(bytes, at as usize) | U8x32::load(bytes, at.wrapping_add(32) as usize);
        if v.ge(U8x32::splat(128u8)).bitmask() != 0 {
            return at;
        }
        at = at.wrapping_add(64);
    }
    if at < n {
        let t: U8x32 = U8x32::load(bytes, n.wrapping_sub(64) as usize)
            | U8x32::load(bytes, n.wrapping_sub(32) as usize);
        if t.ge(U8x32::splat(128u8)).bitmask() != 0 {
            return at;
        }
    }
    n
}
/// Keiser-Lemire and scalar validator for [[std.bytes.validate_utf8]] starting from a verified
/// pure-ASCII prefix `bytes[0..at0]`. Pinpoints and validates the first non-ASCII scalar inline
/// (catching single-error inputs and trailing multi-byte strings without vector setup), then
/// covers remaining `35..=66`-byte inputs with two overlapping 32-byte blocks and `>= 67`-byte
/// inputs with doubling 64-byte runs (up to [[UTF8_RUN_MAX]]).
fn validate_utf8_nonascii(bytes: &[u8], at0: u64) -> Result<(), Malformed> {
    let n: u64 = bytes.len() as u64;
    let mut at: u64 = if at0 < n && bytes[at0 as usize] < 128 {
        find_non_ascii_near(bytes, at0)
    } else {
        at0
    };
    if at >= n {
        return Ok(());
    }
    at = at.wrapping_add(utf8_step_non_ascii(bytes, at, bytes[at as usize])?);
    if at == n {
        return Ok(());
    }
    if n >= 35 && n.wrapping_sub(at) >= 16 {
        while at < 3 {
            let b: u8 = bytes[at as usize];
            if b < 128 {
                at = at.wrapping_add(1);
            } else {
                at = at.wrapping_add(utf8_step_non_ascii(bytes, at, b)?);
            }
        }
        let prev_hi: U8x32 = U8x32::from_array(UTF8_PREV_HI);
        let prev_lo: U8x32 = U8x32::from_array(UTF8_PREV_LO);
        let cur_hi: U8x32 = U8x32::from_array(UTF8_CUR_HI);
        let nib: U8x32 = U8x32::splat(15);
        let sh4: U8x32 = U8x32::splat(4);
        let lead3: U8x32 = U8x32::splat(96);
        let lead4: U8x32 = U8x32::splat(112);
        if n < 67 {
            let b1: u64 = n.wrapping_sub(32);
            let b0: u64 = if at.wrapping_add(32) <= n { at } else { b1 };
            let w0 = &bytes[b0.wrapping_sub(3) as usize..b0.wrapping_add(32) as usize];
            let w1 = &bytes[b1.wrapping_sub(3) as usize..b1.wrapping_add(32) as usize];
            if w0.len() >= 35 && w1.len() >= 35 {
                let (p0, c0) = kl_eval32(
                    U8x32::load(w0, 0),
                    U8x32::load(w0, 1),
                    U8x32::load(w0, 2),
                    U8x32::load(w0, 3),
                    prev_hi,
                    prev_lo,
                    cur_hi,
                    nib,
                    sh4,
                    lead3,
                    lead4,
                );
                let (p1, c1) = kl_eval32(
                    U8x32::load(w1, 0),
                    U8x32::load(w1, 1),
                    U8x32::load(w1, 2),
                    U8x32::load(w1, 3),
                    prev_hi,
                    prev_lo,
                    cur_hi,
                    nib,
                    sh4,
                    lead3,
                    lead4,
                );
                if kl_is_valid(p0 | p1, c0 | c1) {
                    at = n;
                }
            }
        } else {
            let mut run: u64 = 64;
            while at < n {
                let blk: u64 = if n.wrapping_sub(at) >= 64 {
                    at
                } else {
                    n.wrapping_sub(64)
                };
                let b0: U8x32 = U8x32::load(bytes, blk as usize);
                let b1: U8x32 = U8x32::load(bytes, blk.wrapping_add(32) as usize);
                if (b0 | b1).ge(U8x32::splat(128u8)).bitmask() != 0 {
                    let room: u64 = n.wrapping_sub(blk) & !63;
                    let take: u64 = if run < room { run } else { room };
                    let mut pairs: U8x32 = U8x32::splat(0);
                    let mut conts: U8x32 = U8x32::splat(0);
                    // `w[j + 3]` is `bytes[blk + j]`: each block finds its three bytes back in `w`.
                    let w = &bytes[blk.wrapping_sub(3) as usize..blk.wrapping_add(take) as usize];
                    if w.len() >= 67 {
                        let last: u64 = (w.len() as u64).wrapping_sub(67);
                        let mut j: u64 = 0;
                        while j <= last {
                            let (pair0, cont0) = kl_eval32(
                                U8x32::load(w, j as usize),
                                U8x32::load(w, j.wrapping_add(1) as usize),
                                U8x32::load(w, j.wrapping_add(2) as usize),
                                U8x32::load(w, j.wrapping_add(3) as usize),
                                prev_hi,
                                prev_lo,
                                cur_hi,
                                nib,
                                sh4,
                                lead3,
                                lead4,
                            );
                            let (pair1, cont1) = kl_eval32(
                                U8x32::load(w, j.wrapping_add(32) as usize),
                                U8x32::load(w, j.wrapping_add(33) as usize),
                                U8x32::load(w, j.wrapping_add(34) as usize),
                                U8x32::load(w, j.wrapping_add(35) as usize),
                                prev_hi,
                                prev_lo,
                                cur_hi,
                                nib,
                                sh4,
                                lead3,
                                lead4,
                            );
                            pairs |= pair0 | pair1;
                            conts |= cont0 | cont1;
                            j = j.wrapping_add(64);
                        }
                    }
                    if !kl_is_valid(pairs, conts) {
                        break;
                    }
                    at = blk.wrapping_add(take);
                    if run < UTF8_RUN_MAX {
                        run = run.wrapping_add(run);
                    }
                } else {
                    if utf8_rewind_incomplete(bytes, at) != at {
                        break;
                    }
                    if blk.wrapping_add(64) == n {
                        return Ok(());
                    }
                    at = find_non_ascii(bytes, blk.wrapping_add(64), n);
                    if at == n {
                        return Ok(());
                    }
                    run = 64;
                }
            }
        }
        at = utf8_rewind_incomplete(bytes, at);
    }
    while at < n {
        let b: u8 = bytes[at as usize];
        if b < 128 {
            if n.wrapping_sub(at) >= 67 {
                at = ascii_prefix_end(bytes, at.wrapping_add(1));
            } else {
                at = at.wrapping_add(1);
            }
        } else {
            at = at.wrapping_add(utf8_step_non_ascii(bytes, at, b)?);
        }
    }
    Ok(())
}
/// Pinpoints the first byte `>= 128` at or after `at0` within a short window (`<= 64` bytes) via
/// inline 32-byte SIMD and 8-byte SWAR probes without a cross-shard call to `find_non_ascii`.
#[inline(always)]
fn find_non_ascii_near(bytes: &[u8], at0: u64) -> u64 {
    let n: u64 = bytes.len() as u64;
    let mut at: u64 = at0;
    if n >= 32 && at <= n.wrapping_sub(32) {
        let m: u32 = U8x32::load(bytes, at as usize)
            .ge(U8x32::splat(128u8))
            .bitmask();
        if m != 0 {
            return at.wrapping_add(m.trailing_zeros() as u32 as u64);
        }
        at = at.wrapping_add(32);
        if at <= n.wrapping_sub(32) {
            let m2: u32 = U8x32::load(bytes, at as usize)
                .ge(U8x32::splat(128u8))
                .bitmask();
            if m2 != 0 {
                return at.wrapping_add(m2.trailing_zeros() as u32 as u64);
            }
            at = at.wrapping_add(32);
        }
    }
    while n >= 8 && at <= n.wrapping_sub(8) {
        let h: u64 = load_u64_le(bytes, at) & 0x8080_8080_8080_8080;
        if h != 0 {
            return at.wrapping_add(h.trailing_zeros() as u64 >> 3u64);
        }
        at = at.wrapping_add(8);
    }
    while at < n && bytes[at as usize] < 128 {
        at = at.wrapping_add(1);
    }
    at
}
/// Validates one non-ASCII UTF-8 scalar `b = bytes[i]` (`b >= 128`, `i < bytes.len`), returning
/// its byte width (`2..=4`). Fast-paths 2-byte leads past [[utf8_second_bounds]].
#[inline]
fn utf8_step_non_ascii(bytes: &[u8], i: u64, b: u8) -> Result<u64, Malformed> {
    if b < 194 || b > 244 {
        return Err(Malformed);
    }
    if b < 224 {
        check_utf8_byte(bytes, i.wrapping_add(1), 128, 191)?;
        return Ok(2);
    }
    let (lo, hi): (u8, u8) = utf8_second_bounds(b);
    check_utf8_byte(bytes, i.wrapping_add(1), lo, hi)?;
    check_utf8_byte(bytes, i.wrapping_add(2), 128, 191)?;
    if b >= 240 {
        check_utf8_byte(bytes, i.wrapping_add(3), 128, 191)?;
        Ok(4)
    } else {
        Ok(3)
    }
}
/// Keiser-Lemire nibble tables for [[validate_utf8_slow]], each repeated per 16-byte lane.
/// A pair `(prev, cur)` of adjacent bytes is malformed when the three lookups share a bit:
/// `0x01` lead then non-continuation, `0x02` ASCII then continuation, `0x04` overlong 3-byte,
/// `0x08` past U+10FFFF, `0x10` surrogate, `0x20` overlong 2-byte, `0x40` overlong 4-byte (and
/// past U+10FFFF after an `F5..FF` lead), `0x80` continuation then continuation (legal only as
/// a third or fourth byte).
const UTF8_PREV_HI: [u8; 32] = repeat_lut16_to_32([
    0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x80, 0x80, 0x80, 0x80, 0x21, 0x01, 0x15, 0x49,
]);

const UTF8_PREV_LO: [u8; 32] = repeat_lut16_to_32([
    0xe7, 0xa3, 0x83, 0x83, 0x8b, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xdb, 0xcb, 0xcb,
]);

const UTF8_CUR_HI: [u8; 32] = repeat_lut16_to_32([
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0xe6, 0xae, 0xba, 0xba, 0x01, 0x01, 0x01, 0x01,
]);

/// Keiser-Lemire error-bit evaluation for one 32-byte chunk `c` and its three preceding bytes
/// `p1..p3`, kept register-only so every caller keeps its own proven bounds-check-free loads.
/// Bit `0x80` of the two `sat_sub`s marks 3/4-byte leads two back and 4-byte leads three back
/// (XOR is valid because two leads in a row are already flagged as `0x01` in `pair`).
#[inline(always)]
fn kl_eval32(
    p3: U8x32,
    p2: U8x32,
    p1: U8x32,
    c: U8x32,
    prev_hi: U8x32,
    prev_lo: U8x32,
    cur_hi: U8x32,
    nib: U8x32,
    sh4: U8x32,
    lead3: U8x32,
    lead4: U8x32,
) -> (U8x32, U8x32) {
    let pair: U8x32 =
        prev_hi.swizzle(p1 >> sh4) & prev_lo.swizzle(p1 & nib) & cur_hi.swizzle(c >> sh4);
    let cont: U8x32 = pair ^ p2.sat_sub(lead3) ^ p3.sat_sub(lead4);
    (pair, cont)
}
/// Reduces accumulated Keiser-Lemire `(pairs, conts)` vectors to whether all checked lanes are valid.
#[inline(always)]
fn kl_is_valid(pairs: U8x32, conts: U8x32) -> bool {
    let bad: U8x32 = (pairs & U8x32::splat(127)) | (conts & U8x32::splat(128));
    (!bad.eq(U8x32::splat(0u8))).bitmask() == 0
}
/// Most bytes [[validate_utf8_slow]] checks as one run of 64-byte blocks before it tests the
/// run for an error and probes for ASCII again.
const UTF8_RUN_MAX: u64 = 65536;

/// Rewinds `at` past any trailing incomplete UTF-8 lead (`<= 3` bytes) in `bytes[0..at]`.
/// Checks lead-byte thresholds only, even for malformed input. Use [[std.bytes.utf8_safe_prefix_len]]
/// to retain only prefixes that could still form a valid scalar.
#[inline]
fn utf8_rewind_incomplete(bytes: &[u8], at: u64) -> u64 {
    assert!(at <= bytes.len() as u64);
    if at >= 1 && bytes[(at - 1) as usize] >= 192 {
        at - 1
    } else if at >= 2 && bytes[(at - 2) as usize] >= 224 {
        at - 2
    } else if at >= 3 && bytes[(at - 3) as usize] >= 240 {
        at - 3
    } else {
        at
    }
}
/// Advances `start` past the longest pure-ASCII prefix in `d[start..d.len]`, returning the
/// offset of the first byte `>= 128` (or `d.len` when every remaining byte is ASCII): the
/// range `d[start..d.len]` handed to [[std.bytes.find_non_ascii]], so UTF-8 validation and
/// lossy decoding share that one SIMD kernel instead of a second scan.
#[inline]
fn ascii_prefix_end(d: &[u8], start: u64) -> u64 {
    assert!(start <= d.len() as u64);
    find_non_ascii(d, start, d.len() as u64)
}
/// Verifies `bytes[idx]` exists and lies in `lo..=hi`, failing `Malformed` at `idx` (or `bytes.len`).
#[inline]
fn check_utf8_byte(bytes: &[u8], idx: u64, lo: u8, hi: u8) -> Result<(), Malformed> {
    let _ = read_utf8_byte(bytes, idx, lo, hi)?;
    Ok(())
}
/// Inclusive `(lo, hi)` bounds for the second byte of a multi-byte UTF-8 lead `b` (`0xC2..=0xF4`).
/// The single RFC 3629 special-case table shared by `std.bytes.utf8_step` and `std.text.decode_char`.
#[inline]
fn utf8_second_bounds(b: u8) -> (u8, u8) {
    let lo: u8 = if b == 224 {
        160
    } else if b == 240 {
        144
    } else {
        128
    };
    let hi: u8 = if b == 237 {
        159
    } else if b == 244 {
        143
    } else {
        191
    };
    (lo, hi)
}
/// Repeats a 16-byte lookup table twice for in-lane 32-byte [[std.simd.u8x32.swizzle]].
/// Safe to call inside `const` initializers so callers write each 16-byte nibble table once.
#[inline]
const fn repeat_lut16_to_32(t: [u8; 16]) -> [u8; 32] {
    [
        t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8], t[9], t[10], t[11], t[12], t[13],
        t[14], t[15], t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8], t[9], t[10], t[11],
        t[12], t[13], t[14], t[15],
    ]
}
/// Verifies `bytes[idx]` exists and lies in `lo..=hi`, returning it or failing `Malformed` at
/// `idx` (or `bytes.len`).
#[inline]
fn read_utf8_byte(bytes: &[u8], idx: u64, lo: u8, hi: u8) -> Result<u8, Malformed> {
    if idx >= bytes.len() as u64 {
        Err(Malformed)
    } else {
        let b: u8 = bytes[idx as usize];
        if b < lo || b > hi {
            Err(Malformed)
        } else {
            Ok(b)
        }
    }
}
/// Whether `bytes` is well-formed UTF-8 (`std.bytes.is_valid_utf8`).
#[inline]
pub fn is_valid_utf8(bytes: &[u8]) -> bool {
    validate_utf8(bytes).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(b: &[u8]) {
        assert_eq!(is_valid_utf8(b), std::str::from_utf8(b).is_ok(), "{b:x?}");
    }

    #[test]
    fn every_two_bytes_and_the_edges_of_longer_forms_agree_with_rust() {
        for a in 0..=255 {
            for b in 0..=255 {
                same(&[a, b]);
                let mut long = vec![b'x'; 100];
                for at in [0, 15, 31, 62, 63, 64, 95, 98] {
                    long[at] = a;
                    long[at + 1] = b;
                    same(&long);
                    long[at] = b'x';
                    long[at + 1] = b'x';
                }
            }
        }
        let edges = [0, 0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xff];
        for a in 0xe0..=0xff {
            for b in edges {
                for c in edges {
                    for d in edges {
                        same(&[a, b, c]);
                        same(&[a, b, c, d]);
                        for at in [0, 29, 30, 31, 61, 70] {
                            let mut long = vec![b'x'; 75];
                            long[at..at + 4].copy_from_slice(&[a, b, c, d]);
                            same(&long);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn text_cut_or_damaged_at_any_place_agrees_with_rust() {
        let text = "\u{434}\u{6771}a\u{1f600}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff} ".repeat(8);
        for from in 0..30 {
            for to in from..text.len() {
                same(&text.as_bytes()[from..to]);
            }
        }
        for at in 0..text.len() {
            for c in [0, 0x80, 0xbf, 0xc3, 0xe0, 0xed, 0xf4, 0xff] {
                let mut b = text.clone().into_bytes();
                b[at] = c;
                same(&b);
            }
        }
    }
}
