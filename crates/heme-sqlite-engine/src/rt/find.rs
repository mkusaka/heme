//! The searches of Blood's `std.bytes` and what they call. Translated from `std/bytes/ops.blood`.
use super::bytes::{load_u32_le, load_u64_le};
use heme_simd::{M8x16, M8x32, U8x16, U8x32};

/// Total out-of-line SIMD/scalar common-prefix scan: used by [[std.bytes.common_prefix_len]]
/// when `min(a.len, b.len) > 16` and the opening 8 bytes already matched, and by [[eq_long]]
/// (which uses it for equal-length slices of any length).
pub(super) fn common_prefix_len_long(a: &[u8], b: &[u8]) -> u64 {
    let n: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    let sa = &a[..n as usize];
    let sb = &b[..n as usize];
    let mut at: u64 = 0;
    if sa.len() as u64 == n && sb.len() as u64 == n {
        if n >= 256 {
            let limit256: u64 = n.wrapping_sub(256);
            while at <= limit256 {
                let e0: M8x32 = U8x32::load(sa, at as usize).eq(U8x32::load(sb, at as usize))
                    & U8x32::load(sa, at.wrapping_add(32) as usize)
                        .eq(U8x32::load(sb, at.wrapping_add(32) as usize));
                let e1: M8x32 = U8x32::load(sa, at.wrapping_add(64) as usize)
                    .eq(U8x32::load(sb, at.wrapping_add(64) as usize))
                    & U8x32::load(sa, at.wrapping_add(96) as usize)
                        .eq(U8x32::load(sb, at.wrapping_add(96) as usize));
                let e2: M8x32 = U8x32::load(sa, at.wrapping_add(128) as usize)
                    .eq(U8x32::load(sb, at.wrapping_add(128) as usize))
                    & U8x32::load(sa, at.wrapping_add(160) as usize)
                        .eq(U8x32::load(sb, at.wrapping_add(160) as usize));
                let e3: M8x32 = U8x32::load(sa, at.wrapping_add(192) as usize)
                    .eq(U8x32::load(sb, at.wrapping_add(192) as usize))
                    & U8x32::load(sa, at.wrapping_add(224) as usize)
                        .eq(U8x32::load(sb, at.wrapping_add(224) as usize));
                if ((e0 & e1) & (e2 & e3)).bitmask() != 0xffff_ffff {
                    break;
                }
                at = at.wrapping_add(256);
            }
        }
        if n >= 128 {
            let limit: u64 = n.wrapping_sub(128);
            while at <= limit {
                let e0: M8x32 = U8x32::load(sa, at as usize).eq(U8x32::load(sb, at as usize))
                    & U8x32::load(sa, at.wrapping_add(32) as usize)
                        .eq(U8x32::load(sb, at.wrapping_add(32) as usize));
                let e1: M8x32 = U8x32::load(sa, at.wrapping_add(64) as usize)
                    .eq(U8x32::load(sb, at.wrapping_add(64) as usize))
                    & U8x32::load(sa, at.wrapping_add(96) as usize)
                        .eq(U8x32::load(sb, at.wrapping_add(96) as usize));
                if (e0 & e1).bitmask() != 0xffff_ffff {
                    break;
                }
                at = at.wrapping_add(128);
            }
        }
        if n >= 32 {
            let lim32: u64 = n.wrapping_sub(32);
            while at <= lim32 {
                let diff: u32 =
                    (!U8x32::load(sa, at as usize).eq(U8x32::load(sb, at as usize))).bitmask();
                if diff != 0 {
                    return at.wrapping_add(diff.trailing_zeros() as u32 as u64);
                }
                at = at.wrapping_add(32);
            }
        }
        if n >= 16 && at <= n.wrapping_sub(16) {
            let diff: u32 =
                (!U8x16::load(sa, at as usize).eq(U8x16::load(sb, at as usize))).bitmask();
            if diff != 0 {
                return at.wrapping_add(diff.trailing_zeros() as u32 as u64);
            }
            at = at.wrapping_add(16);
        }
        if at < n && n >= 16 {
            let tail: u64 = n.wrapping_sub(16);
            let diff: u32 =
                (!U8x16::load(sa, tail as usize).eq(U8x16::load(sb, tail as usize))).bitmask();
            if diff != 0 {
                return tail.wrapping_add(diff.trailing_zeros() as u32 as u64);
            }
        } else {
            for i in at..n {
                if sa[i as usize] != sb[i as usize] {
                    return i;
                }
            }
        }
    }
    n
}

/// Out-of-line single-byte wrapper so [[std.bytes.find]] stays compact at multi-byte call sites.
fn find_byte_one(buf: &[u8], from: u64, to: u64, needle: u8) -> u64 {
    if from <= to && to <= buf.len() as u64 {
        find_byte(buf, from, to, needle)
    } else {
        to
    }
}

/// [[std.bytes.find]] for needles of length `2..=3` or `>= 9` over `sub`.
fn find_pair_slice(sub: &[u8], needle: &[u8]) -> u64 {
    let m: u64 = needle.len() as u64;
    let n: u64 = sub.len() as u64;
    if m < 2 || n < m {
        return n;
    }
    let (k1, k2) = find_pair_offsets(needle);
    if k1 >= m || k2 >= m {
        return n;
    }
    let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
    let c1: u8 = needle[k1 as usize];
    let c2: u8 = needle[k2 as usize];
    let a = &sub[k1 as usize..k1.wrapping_add(starts) as usize];
    let b = &sub[k2 as usize..k2.wrapping_add(starts) as usize];
    let mut at: u64 = 0;
    if a.len() as u64 == starts && b.len() as u64 == starts {
        if starts >= 128 {
            let limit128: u64 = starts.wrapping_sub(128);
            while at <= limit128 {
                let (hit_at, lo, hi): (u64, u64, u64) = scan_pair128(a, b, at, starts, c1, c2);
                at = hit_at;
                if (lo | hi) == 0 {
                    break;
                }
                let mut base: u64 = if lo != 0 { at } else { at.wrapping_add(64) };
                let mut mask: u64 = if lo != 0 { lo } else { hi };
                let mut rest: u64 = if lo != 0 { hi } else { 0 };
                while mask != 0 {
                    let cand: u64 = base.wrapping_add(mask.trailing_zeros() as u64 & 63);
                    if cand < starts && holds_at(sub, cand, needle) {
                        return cand;
                    }
                    mask = clear_lowest(mask);
                    if mask == 0 {
                        if rest == 0 {
                            break;
                        }
                        mask = rest;
                        rest = 0;
                        base = at.wrapping_add(64);
                    }
                }
                at = at.wrapping_add(128);
            }
        }
        while starts.wrapping_sub(at) >= 32 {
            let mut pm: u64 = pair_eq32(a, b, at, c1, c2).bitmask() as u64;
            while pm != 0 {
                let cand: u64 = at.wrapping_add(pm.trailing_zeros() as u64 & 31);
                if cand < starts && holds_at(sub, cand, needle) {
                    return cand;
                }
                pm = clear_lowest(pm);
            }
            at = at.wrapping_add(32);
        }
        while at < starts {
            if a[at as usize] == c1
                && b[at as usize] == c2
                && at < starts
                && holds_at(sub, at, needle)
            {
                return at;
            }
            at = at.wrapping_add(1);
        }
    }
    n
}

/// [[std.bytes.find]] for `4..=8`-byte needles verified by two overlapping `u32` words. Scans
/// 128-byte (4x32-lane) then 32-byte SIMD pair blocks with branchless low/high 64-byte hit
/// selection. When a false positive occurs within [[PAIR_SWAP_GAP]] bytes of the start or the
/// prior false positive (up to [[PAIR_SWAP_MAX]] times), rotates a mismatching byte into the pair
/// while preserving distinct pair byte values: if it already equals `c1` or `c2`, only that
/// slot's offset moves (so distinct bytes never collapse onto one, e.g. `"e   e"` onto
/// `(' ', ' ')`); otherwise it enters `k1` and the prior `k1` shifts into `k2`.
#[inline(always)]
fn find_pair_u32(
    sub: &[u8],
    k1_0: u64,
    k2_0: u64,
    tail: u64,
    c1_0: u8,
    c2_0: u8,
    w0: u32,
    w1: u32,
) -> u64 {
    let m: u64 = tail.wrapping_add(4);
    let n: u64 = sub.len() as u64;
    if n < m || tail > 4 || k1_0 >= m || k2_0 >= m {
        return n;
    }
    let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
    let mut k1: u64 = k1_0;
    let mut k2: u64 = k2_0;
    let mut c1: u8 = c1_0;
    let mut c2: u8 = c2_0;
    let mut cur: u64 = 0;
    let mut swaps: u64 = 0;
    loop {
        let a = &sub[k1 as usize..k1.wrapping_add(starts) as usize];
        let b = &sub[k2 as usize..k2.wrapping_add(starts) as usize];
        if a.len() as u64 != starts || b.len() as u64 != starts {
            return n;
        }
        let mut at: u64 = cur;
        let mut last_fp: u64 = cur;
        let mut swapped: bool = false;
        if starts >= 128 {
            let limit128: u64 = starts.wrapping_sub(128);
            while at <= limit128 {
                let (hit_at, lo, hi): (u64, u64, u64) = scan_pair128(a, b, at, starts, c1, c2);
                at = hit_at;
                if (lo | hi) == 0 {
                    break;
                }
                let mut base: u64 = if lo != 0 { at } else { at.wrapping_add(64) };
                let mut mask: u64 = if lo != 0 { lo } else { hi };
                let mut rest: u64 = if lo != 0 { hi } else { 0 };
                while mask != 0 {
                    let cand: u64 = base.wrapping_add(mask.trailing_zeros() as u64 & 63);
                    if cand < starts {
                        let d0: u32 = load_u32_le(sub, cand) ^ w0;
                        let d1: u32 = load_u32_le(sub, cand.wrapping_add(tail)) ^ w1;
                        if (d0 | d1) == 0 {
                            return cand;
                        }
                        if swaps < PAIR_SWAP_MAX && cand.wrapping_sub(last_fp) < PAIR_SWAP_GAP {
                            let k3: u64 = if d0 != 0 {
                                d0.trailing_zeros() as u32 as u64 >> 3u64
                            } else {
                                tail.wrapping_add(d1.trailing_zeros() as u32 as u64 >> 3u64)
                            };
                            if k3 < m {
                                let c3: u8 = u32_pair_byte(w0, w1, tail, k3);
                                if c3 == c1 {
                                    k1 = k3;
                                } else if c3 == c2 {
                                    k2 = k3;
                                } else {
                                    k2 = k1;
                                    c2 = c1;
                                    k1 = k3;
                                    c1 = c3;
                                }
                                cur = cand.wrapping_add(1);
                                swaps = swaps.wrapping_add(1);
                                swapped = true;
                                break;
                            }
                        }
                        last_fp = cand;
                    }
                    mask = clear_lowest(mask);
                    if mask == 0 {
                        if rest == 0 {
                            break;
                        }
                        mask = rest;
                        rest = 0;
                        base = at.wrapping_add(64);
                    }
                }
                if swapped {
                    break;
                }
                at = at.wrapping_add(128);
            }
        }
        if swapped {
            continue;
        }
        while starts.wrapping_sub(at) >= 32 {
            let mut pm: u64 = pair_eq32(a, b, at, c1, c2).bitmask() as u64;
            while pm != 0 {
                let cand: u64 = at.wrapping_add(pm.trailing_zeros() as u64 & 31);
                if cand < starts
                    && ((load_u32_le(sub, cand) ^ w0)
                        | (load_u32_le(sub, cand.wrapping_add(tail)) ^ w1))
                        == 0
                {
                    return cand;
                }
                pm = clear_lowest(pm);
            }
            at = at.wrapping_add(32);
        }
        while at < starts {
            if ((load_u32_le(sub, at) ^ w0) | (load_u32_le(sub, at.wrapping_add(tail)) ^ w1)) == 0 {
                return at;
            }
            at = at.wrapping_add(1);
        }
        return n;
    }
}

/// Inline scalar scan for single-needle ranges shorter than 16 bytes.
#[inline]
fn find_byte_near(buf: &[u8], from: u64, to: u64, needle: u8) -> u64 {
    assert!(from <= to && to <= buf.len() as u64);
    let mut i: u64 = from;
    while i < to {
        if buf[i as usize] == needle {
            return i;
        }
        i = i.wrapping_add(1);
    }
    to
}

/// Out-of-line continuation for `find_byte` after the three inline 32-byte probes covering
/// `[from, from + 96)` missed (`to - from > 128`), starting [[find_mid_rest]] at `from + 96`
/// and handing `to - from > FIND_BYTE_MID_LIMIT` to [[find_byte_far]].
fn find_byte_wide(buf: &[u8], from: u64, to: u64, needle: u8) -> u64 {
    assert!(from <= to && to.wrapping_sub(from) > 128 && to <= buf.len() as u64);
    let rem: u64 = to.wrapping_sub(from);
    let mid_to: u64 = if rem > FIND_BYTE_MID_LIMIT {
        from.wrapping_add(FIND_BYTE_MID_LIMIT)
    } else {
        to
    };
    let r: u64 = find_mid_rest(
        &buf[..mid_to as usize],
        from.wrapping_add(96),
        needle,
        needle,
        needle,
    );
    if r == mid_to && mid_to < to {
        find_byte_far(&buf[..to as usize], mid_to, needle)
    } else {
        r
    }
}

/// Overlapping final 16-byte probe of `buf[0..to]` after the earlier 16-byte probe missed:
/// `16..=32` tails via [[find_simd_prefix]] and `16..=31` tails via [[std.bytes.find_byte]].
#[inline(always)]
fn find_last16(buf: &[u8], to: u64, a: u8, b: u8, c: u8) -> u64 {
    if to >= 16 && to <= buf.len() as u64 {
        let tail: u64 = to.wrapping_sub(16);
        let m: u32 = match16_any(U8x16::load(buf, tail as usize), a, b, c).bitmask();
        if m != 0 {
            return tail.wrapping_add(m.trailing_zeros() as u32 as u64);
        }
    }
    to
}

/// Overlapping final 32-byte probe of `buf[0..to]` after the earlier probe missed
/// (`33 <= to - from <= 48` via [[find_simd_prefix]], `32..=128` tails via [[std.bytes.find_byte]]).
#[inline(always)]
fn find_last32(buf: &[u8], to: u64, a: u8, b: u8, c: u8) -> u64 {
    if to >= 32 && to <= buf.len() as u64 {
        let tail: u64 = to.wrapping_sub(32);
        let m: u32 = match32_any(U8x32::load(buf, tail as usize), a, b, c).bitmask();
        if m != 0 {
            return tail.wrapping_add(m.trailing_zeros() as u32 as u64);
        }
    }
    to
}

/// 16-byte match mask where `v[i]` is `a`, `b` or `c`.
#[inline(always)]
fn match16_any(v: U8x16, a: u8, b: u8, c: u8) -> M8x16 {
    v.eq(U8x16::splat(a)) | v.eq(U8x16::splat(b)) | v.eq(U8x16::splat(c))
}

/// Bytes covered inline before handing off to the out-of-line 256-byte skip loop.
/// [[std.bytes.find_byte2]] and [[std.bytes.find_byte3]] use `FIND_MID_LIMIT`
/// (`16 + 8*32 = 272`): a 16-byte probe plus eight 2x16-byte OR-reduced steps in
/// [[find_mid_rest]]. [[std.bytes.find_byte]] uses `FIND_BYTE_MID_LIMIT` (`96 + 6*32 = 288`):
/// three inline 32-byte probes plus six full 2x16-byte steps in [[find_mid_rest]], with no
/// trailing 16-byte step.
const FIND_MID_LIMIT: u64 = 272;

#[cold]
fn find_byte2_far(sub: &[u8], from: u64, a: u8, b: u8) -> u64 {
    find_far(sub, from, a, b, b)
}

/// Specialized non-`@inline` entrypoints so LLVM optimizes 2- and 3-needle SWAR searches separately
/// without duplicating [[find_words]].
fn find_byte2_near(buf: &[u8], from: u64, to: u64, a: u8, b: u8) -> u64 {
    find_words(buf, from, to, a, b, b)
}

/// Inline 16/32/48-byte and [[find_mid_rest]] SIMD prefix ladder shared by
/// [[std.bytes.find_byte2]] and [[std.bytes.find_byte3]] over `buf[from..mid_to]` (where
/// `mid_to <= buf.len()` and `mid_to - from >= 16`).
#[inline(always)]
fn find_simd_prefix(buf: &[u8], from: u64, mid_to: u64, a: u8, b: u8, c: u8) -> u64 {
    assert!(from <= mid_to && mid_to.wrapping_sub(from) >= 16 && mid_to <= buf.len() as u64);
    let rem: u64 = mid_to.wrapping_sub(from);
    let b0: u32 = match16_any(U8x16::load(buf, from as usize), a, b, c).bitmask();
    if b0 != 0 {
        from.wrapping_add(b0.trailing_zeros() as u32 as u64)
    } else if rem <= 32 {
        find_last16(buf, mid_to, a, b, c)
    } else if rem <= 48 {
        find_last32(buf, mid_to, a, b, c)
    } else {
        find_mid_rest(&buf[..mid_to as usize], from.wrapping_add(16), a, b, c)
    }
}

#[cold]
fn find_byte3_far(sub: &[u8], from: u64, a: u8, b: u8, c: u8) -> u64 {
    find_far(sub, from, a, b, c)
}

fn find_byte3_near(buf: &[u8], from: u64, to: u64, a: u8, b: u8, c: u8) -> u64 {
    find_words(buf, from, to, a, b, c)
}

/// How common each byte is in ordinary text, 0 the rarest. [[std.bytes.find]] scans for the two
/// bytes of its needle this ranks lowest, so its fast loop seldom stops where the needle is
/// not. The table is the `memchr` crate's (`src/arch/all/packedpair/default_rank.rs`, MIT or
/// Unlicense); it is the only thing taken from that crate.
const BYTE_RANK: [u8; 256] = [
    55, 52, 51, 50, 49, 48, 47, 46, 45, 103, 242, 66, 67, 229, 44, 43, 42, 41, 40, 39, 38, 37, 36,
    35, 34, 33, 56, 32, 31, 30, 29, 28, 255, 148, 164, 149, 136, 160, 155, 173, 221, 222, 134, 122,
    232, 202, 215, 224, 208, 220, 204, 187, 183, 179, 177, 168, 178, 200, 226, 195, 154, 184, 174,
    126, 120, 191, 157, 194, 170, 189, 162, 161, 150, 193, 142, 137, 171, 176, 185, 167, 186, 112,
    175, 192, 188, 156, 140, 143, 123, 133, 128, 147, 138, 146, 114, 223, 151, 249, 216, 238, 236,
    253, 227, 218, 230, 247, 135, 180, 241, 233, 246, 244, 231, 139, 245, 243, 251, 235, 201, 196,
    240, 214, 152, 182, 205, 181, 127, 27, 212, 211, 210, 213, 228, 197, 169, 159, 131, 172, 105,
    80, 98, 96, 97, 81, 207, 145, 116, 115, 144, 130, 153, 121, 107, 132, 109, 110, 124, 111, 82,
    108, 118, 141, 113, 129, 119, 125, 165, 117, 92, 106, 83, 72, 99, 93, 65, 79, 166, 237, 163,
    199, 190, 225, 209, 203, 198, 217, 219, 206, 234, 248, 158, 239, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255,
];

#[inline]
fn holds_at(buf: &[u8], at: u64, needle: &[u8]) -> bool {
    assert!(
        at <= buf.len() as u64
            && needle.len() >= 2
            && (needle.len() as u64) <= (buf.len() as u64).wrapping_sub(at)
    );
    let m: u64 = needle.len() as u64;
    if m <= 3 {
        m == 2
            || (buf[at as usize] == needle[0]
                && buf[at.wrapping_add(1) as usize] == needle[1]
                && buf[at.wrapping_add(2) as usize] == needle[2])
    } else if m <= 8 {
        load_u32_le(buf, at) == load_u32_le(needle, 0)
            && load_u32_le(buf, at.wrapping_add(m).wrapping_sub(4))
                == load_u32_le(needle, m.wrapping_sub(4))
    } else if m <= 16 {
        load_u64_le(buf, at) == load_u64_le(needle, 0)
            && load_u64_le(buf, at.wrapping_add(m).wrapping_sub(8))
                == load_u64_le(needle, m.wrapping_sub(8))
    } else {
        let mut eq_ok: bool = load_u64_le(buf, at.wrapping_add(m).wrapping_sub(8))
            == load_u64_le(needle, m.wrapping_sub(8));
        let mut j: u64 = 0;
        while eq_ok && j.wrapping_add(8) <= m {
            if load_u64_le(buf, at.wrapping_add(j)) != load_u64_le(needle, j) {
                eq_ok = false;
            }
            j = j.wrapping_add(8);
        }
        eq_ok
    }
}

#[inline(always)]
fn pair_eq32(a: &[u8], b: &[u8], at: u64, c1: u8, c2: u8) -> M8x32 {
    assert!(
        at <= a.len() as u64
            && (a.len() as u64).wrapping_sub(at) >= 32
            && at <= b.len() as u64
            && (b.len() as u64).wrapping_sub(at) >= 32
    );
    U8x32::load(a, at as usize).eq(U8x32::splat(c1))
        & U8x32::load(b, at as usize).eq(U8x32::splat(c2))
}

/// Scans 128-byte blocks of `a`/`b` (`a.len == b.len == starts`) starting at `at0` for the first
/// block containing a `(c1, c2)` pair match, returning `(hit_at, lo, hi)` with `(lo | hi) != 0`,
/// or `(next_at, 0, 0)` once fewer than 128 starts remain.
#[inline(always)]
fn scan_pair128(a: &[u8], b: &[u8], at0: u64, starts: u64, c1: u8, c2: u8) -> (u64, u64, u64) {
    let mut at: u64 = at0;
    if a.len() as u64 == starts && b.len() as u64 == starts && starts >= 128 {
        let limit128: u64 = starts.wrapping_sub(128);
        while at <= limit128 {
            let h0: M8x32 = pair_eq32(a, b, at, c1, c2);
            let h1: M8x32 = pair_eq32(a, b, at.wrapping_add(32), c1, c2);
            let h2: M8x32 = pair_eq32(a, b, at.wrapping_add(64), c1, c2);
            let h3: M8x32 = pair_eq32(a, b, at.wrapping_add(96), c1, c2);
            if ((h0 | h1) | (h2 | h3)).bitmask() != 0 {
                let lo: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
                let hi: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64);
                return (at, lo, hi);
            }
            at = at.wrapping_add(128);
        }
    }
    (at, 0, 0)
}

/// Byte spacing below which a false positive triggers rotating a mismatching needle byte into
/// the scanned pair in [[find_pair_u32]].
const PAIR_SWAP_GAP: u64 = 512;

/// Maximum false-positive pair rotations per [[find_pair_u32]] call.
const PAIR_SWAP_MAX: u64 = 2;

/// Byte `k` (`0 <= k < tail + 4`) extracted from overlapping little-endian words `w0` (`0..4`)
/// and `w1` (`tail..tail + 4`) of a `4..=8`-byte needle.
#[inline]
fn u32_pair_byte(w0: u32, w1: u32, tail: u64, k: u64) -> u8 {
    if k < 4 {
        w0.wrapping_shr(k.wrapping_mul(8) as u32) as u8
    } else {
        w1.wrapping_shr(k.wrapping_sub(tail).wrapping_mul(8) as u32) as u8
    }
}

const FIND_BYTE_MID_LIMIT: u64 = 288;

#[cold]
fn find_byte_far(sub: &[u8], from: u64, needle: u8) -> u64 {
    find_far(sub, from, needle, needle, needle)
}

/// Inline prefix scan over `sub = buf[0..mid_to]` starting at `at0` after earlier inline
/// probe(s): runs 2x16-byte OR-reduced chunks via literal `n - 32u64` so the bounds checker
/// elides all loop load checks, and finishes any remaining `< 32`-byte tail with at most two
/// 16-byte masks.
#[inline(always)]
fn find_mid_rest(sub: &[u8], at0: u64, a: u8, b: u8, c: u8) -> u64 {
    let n: u64 = sub.len() as u64;
    if sub.len() as u64 == n && n >= 32 {
        let mut at: u64 = at0;
        let lim32: u64 = n.wrapping_sub(32);
        while at <= lim32 {
            let m0: M8x16 = match16_any(U8x16::load(sub, at as usize), a, b, c);
            let m1: M8x16 = match16_any(U8x16::load(sub, at.wrapping_add(16) as usize), a, b, c);
            if (m0 | m1).any() {
                return find_first32(at, m0, m1);
            }
            at = at.wrapping_add(32);
        }
        return find_tail16(sub, at, a, b, c);
    }
    n
}

/// 32-byte match mask where `v[i]` is `a`, `b` or `c`.
#[inline(always)]
fn match32_any(v: U8x32, a: u8, b: u8, c: u8) -> M8x32 {
    v.eq(U8x32::splat(a)) | v.eq(U8x32::splat(b)) | v.eq(U8x32::splat(c))
}

/// Out-of-line search past [[FIND_BYTE_MID_LIMIT]] (288) for [[std.bytes.find_byte]] and past
/// [[FIND_MID_LIMIT]] (272) for [[std.bytes.find_byte2]]/[[std.bytes.find_byte3]] over
/// `sub = buf[0..to]`: coarse 256-byte (8x32) skip with `.any()`, 4x16-byte (64-byte)
/// branchless-decode loop, and [[find_tail16]]. Specialized for 1/2/3 needles via
/// `@inline(always)`. Uses literal block sizes so the bounds checker proves all loads in-bounds.
#[inline(always)]
fn find_far(sub: &[u8], from: u64, a: u8, b: u8, c: u8) -> u64 {
    let n: u64 = sub.len() as u64;
    if from >= n {
        return n;
    }
    let mut at: u64 = from;
    if sub.len() as u64 == n && n >= 16 {
        if n >= 256 {
            let lim256: u64 = n.wrapping_sub(256);
            while at <= lim256 {
                let q0: M8x32 = match32_any(U8x32::load(sub, at as usize), a, b, c)
                    | match32_any(U8x32::load(sub, at.wrapping_add(32) as usize), a, b, c);
                let q1: M8x32 =
                    match32_any(U8x32::load(sub, at.wrapping_add(64) as usize), a, b, c)
                        | match32_any(U8x32::load(sub, at.wrapping_add(96) as usize), a, b, c);
                let q2: M8x32 =
                    match32_any(U8x32::load(sub, at.wrapping_add(128) as usize), a, b, c)
                        | match32_any(U8x32::load(sub, at.wrapping_add(160) as usize), a, b, c);
                let q3: M8x32 =
                    match32_any(U8x32::load(sub, at.wrapping_add(192) as usize), a, b, c)
                        | match32_any(U8x32::load(sub, at.wrapping_add(224) as usize), a, b, c);
                if ((q0 | q1) | (q2 | q3)).any() {
                    break;
                }
                at = at.wrapping_add(256);
            }
            if at == n {
                return n;
            }
        }
        if n >= 64 {
            let lim64: u64 = n.wrapping_sub(64);
            while at <= lim64 {
                let m0: M8x16 = match16_any(U8x16::load(sub, at as usize), a, b, c);
                let m1: M8x16 =
                    match16_any(U8x16::load(sub, at.wrapping_add(16) as usize), a, b, c);
                let m2: M8x16 =
                    match16_any(U8x16::load(sub, at.wrapping_add(32) as usize), a, b, c);
                let m3: M8x16 =
                    match16_any(U8x16::load(sub, at.wrapping_add(48) as usize), a, b, c);
                if ((m0 | m1) | (m2 | m3)).any() {
                    let lo: u32 = m0.bitmask() | (m1.bitmask() << 16u32);
                    let hi: u32 = m2.bitmask() | (m3.bitmask() << 16u32);
                    let mask: u64 = lo as u64 | ((hi as u64) << 32u64);
                    return at.wrapping_add(mask.trailing_zeros() as u64);
                }
                at = at.wrapping_add(64);
            }
            if at == n {
                return n;
            }
        }
        return find_tail16(sub, at, a, b, c);
    }
    while at < n {
        let ch: u8 = sub[at as usize];
        if ch == a || ch == b || ch == c {
            return at;
        }
        at = at.wrapping_add(1);
    }
    n
}

/// The first `a`, `b` or `c` in a range shorter than 16 bytes, or `to`: up to two overlapping
/// 8-byte SWAR words for `8..=15`, and a byte loop below 8.
#[inline(always)]
fn find_words(buf: &[u8], from: u64, to: u64, a: u8, b: u8, c: u8) -> u64 {
    if from >= to || to > buf.len() as u64 {
        return to;
    }
    let n: u64 = to.wrapping_sub(from);
    let sub = &buf[from as usize..to as usize];
    if sub.len() as u64 == n {
        if n >= 8 {
            let pat_a: u64 = (a as u64).wrapping_mul(0x0101_0101_0101_0101);
            let pat_b: u64 = (b as u64).wrapping_mul(0x0101_0101_0101_0101);
            let pat_c: u64 = (c as u64).wrapping_mul(0x0101_0101_0101_0101);
            let w0: u64 = load_u64_le(sub, 0);
            let m0: u64 =
                matching_lanes(w0, pat_a) | matching_lanes(w0, pat_b) | matching_lanes(w0, pat_c);
            if m0 != 0 {
                return from.wrapping_add(first_lane(m0));
            }
            let tail: u64 = n.wrapping_sub(8);
            if tail > 0 {
                let w1: u64 = load_u64_le(sub, tail);
                let m1: u64 = matching_lanes(w1, pat_a)
                    | matching_lanes(w1, pat_b)
                    | matching_lanes(w1, pat_c);
                if m1 != 0 {
                    return from.wrapping_add(tail).wrapping_add(first_lane(m1));
                }
            }
            return to;
        }
        for i in 0..n {
            let ch: u8 = sub[i as usize];
            if ch == a || ch == b || ch == c {
                return from.wrapping_add(i);
            }
        }
    }
    to
}

/// Earliest set lane across two adjacent 16-byte masks starting at `at`, assuming at least one hit.
#[inline(always)]
fn find_first32(at: u64, m0: M8x16, m1: M8x16) -> u64 {
    let lo: u32 = m0.bitmask();
    if lo != 0 {
        at.wrapping_add(lo.trailing_zeros() as u32 as u64)
    } else {
        at.wrapping_add(16)
            .wrapping_add(m1.bitmask().trailing_zeros() as u32 as u64)
    }
}

/// Finishes the remaining `sub[at..sub.len]` (at most 63 bytes) using 16-byte loads and one
/// overlapping 16-byte tail load when `sub.len >= 16`.
#[inline(always)]
fn find_tail16(sub: &[u8], at0: u64, a: u8, b: u8, c: u8) -> u64 {
    let n: u64 = sub.len() as u64;
    if sub.len() as u64 == n && n >= 16 {
        let lim16: u64 = n.wrapping_sub(16);
        let mut at: u64 = at0;
        while at <= lim16 {
            let m: M8x16 = match16_any(U8x16::load(sub, at as usize), a, b, c);
            if m.any() {
                return at.wrapping_add(m.bitmask().trailing_zeros() as u32 as u64);
            }
            at = at.wrapping_add(16);
        }
        if at < n {
            let m: M8x16 = match16_any(U8x16::load(sub, lim16 as usize), a, b, c);
            if m.any() {
                let bits: u32 = m.bitmask().wrapping_shr(at.wrapping_sub(lim16) as u32);
                if bits != 0 {
                    return at.wrapping_add(bits.trailing_zeros() as u32 as u64);
                }
            }
        }
    }
    n
}

/// Which byte of `bits` (its low set bit per matching lane, bit 7 of each byte) matched first.
fn first_lane(bits: u64) -> u64 {
    bits.trailing_zeros() as u64 >> 3
}

/// The low set high-bit marks the first matching byte; borrows can also mark later lanes.
fn matching_lanes(word: u64, pat: u64) -> u64 {
    let x: u64 = word ^ pat;
    x.wrapping_sub(0x0101_0101_0101_0101) & !x & 0x8080_8080_8080_8080
}

/// Number of consecutive equal bytes starting at offset zero, up to the shorter length.
#[inline(always)]
pub fn common_prefix_len(a: &[u8], b: &[u8]) -> u64 {
    let n: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    if n >= 8 {
        let x0: u64 = load_u64_le(a, 0) ^ load_u64_le(b, 0);
        if x0 != 0 {
            return x0.trailing_zeros() as u64 >> 3u64;
        }
        if n <= 16 {
            let off: u64 = n.wrapping_sub(8);
            let x1: u64 = load_u64_le(a, off) ^ load_u64_le(b, off);
            return if x1 != 0 {
                off.wrapping_add(x1.trailing_zeros() as u64 >> 3u64)
            } else {
                n
            };
        }
        return common_prefix_len_long(a, b);
    }
    if n == 0 || a[0] != b[0] {
        return 0;
    }
    let mut i: u64 = 1;
    while i < n {
        if a[i as usize] != b[i as usize] {
            return i;
        }
        i = i.wrapping_add(1);
    }
    n
}

/// The offset of the first `needle` in `buf[from..to]`, or `to` when there is none; an empty
/// needle is at `from`. This is the one search for a run of bytes, under `std.text.find` and
/// its family too. It looks for the needle's two rarest bytes at their distance apart
/// ([[BYTE_RANK]]) and compares the whole needle only where both are, so text without them
/// passes at under half an instruction a byte. When the pair is everywhere and the needle is
/// not, it is the plain loop: up to `needle.len` comparisons at each offset.
#[inline]
pub fn find(buf: &[u8], from: u64, to: u64, needle: &[u8]) -> u64 {
    assert!(from <= to && to <= buf.len() as u64);
    let result__: u64 = 'body: {
        let m: u64 = needle.len() as u64;
        if m == 0 {
            from
        } else if to.wrapping_sub(from) < m {
            to
        } else if m >= 4 && m <= 8 {
            let (k1, k2) = find_pair_offsets(needle);
            if k1 >= m || k2 >= m {
                break 'body to;
            }
            let tail: u64 = m.wrapping_sub(4);
            let w0: u32 = load_u32_le(needle, 0);
            let w1: u32 = load_u32_le(needle, tail);
            from.wrapping_add(find_pair_u32(
                &buf[from as usize..to as usize],
                k1,
                k2,
                tail,
                needle[k1 as usize],
                needle[k2 as usize],
                w0,
                w1,
            ))
        } else if m == 1 {
            find_byte_one(buf, from, to, needle[0])
        } else {
            from.wrapping_add(find_pair_slice(&buf[from as usize..to as usize], needle))
        }
    };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

/// The offset of the first `needle` in `buf[from..to]`, or `to` when there is none. Under 16
/// bytes, scans inline with a scalar byte loop ([[find_byte_near]]). For `16..=31` bytes, probes
/// two overlapping 16-byte blocks with `match16_any` at `from` and `find_last16` at `to - 16`.
/// From 32 bytes, probes up to three inline 32-byte blocks at `from`, `from + 32`, and
/// `from + 64`, using an overlapping `find_last32` tail at `to - 32` for `32..=128`, and hands
/// `to - from > 128` to the out-of-line [[find_byte_wide]] (passed `from` directly, starting
/// [[find_mid_rest]] at `from + 96`, up to six 2x16-byte OR-reduced steps via `.any()`,
/// deferring `.bitmask()` until a hit on 16-lane masks to avoid wide-mask scalarization on NEON;
/// and [[find_byte_far]] for 256-byte (8x32) skips when `to - from > FIND_BYTE_MID_LIMIT`).
#[inline(always)]
pub fn find_byte(buf: &[u8], from: u64, to: u64, needle: u8) -> u64 {
    assert!(from <= to && to <= buf.len() as u64);
    let result__: u64 = {
        let rem: u64 = to.wrapping_sub(from);
        if rem < 16 {
            find_byte_near(buf, from, to, needle)
        } else if rem < 32 {
            let b0: u32 =
                match16_any(U8x16::load(buf, from as usize), needle, needle, needle).bitmask();
            if b0 != 0 {
                from.wrapping_add(b0.trailing_zeros() as u32 as u64)
            } else {
                find_last16(buf, to, needle, needle, needle)
            }
        } else {
            let nv: U8x32 = U8x32::splat(needle);
            let b0: u32 = U8x32::load(buf, from as usize).eq(nv).bitmask();
            if b0 != 0 {
                from.wrapping_add(b0.trailing_zeros() as u32 as u64)
            } else if rem <= 64 {
                find_last32(buf, to, needle, needle, needle)
            } else {
                let b1: u32 = U8x32::load(buf, from.wrapping_add(32) as usize)
                    .eq(nv)
                    .bitmask();
                if b1 != 0 {
                    from.wrapping_add(32)
                        .wrapping_add(b1.trailing_zeros() as u32 as u64)
                } else if rem <= 96 {
                    find_last32(buf, to, needle, needle, needle)
                } else {
                    let b2: u32 = U8x32::load(buf, from.wrapping_add(64) as usize)
                        .eq(nv)
                        .bitmask();
                    if b2 != 0 {
                        from.wrapping_add(64)
                            .wrapping_add(b2.trailing_zeros() as u32 as u64)
                    } else if rem <= 128 {
                        find_last32(buf, to, needle, needle, needle)
                    } else {
                        find_byte_wide(buf, from, to, needle)
                    }
                }
            }
        }
    };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

/// The first of either needle in `buf[from..to]`, or `to`.
#[inline]
pub fn find_byte2(buf: &[u8], from: u64, to: u64, a: u8, b: u8) -> u64 {
    assert!(from <= to && to <= buf.len() as u64);
    let result__: u64 = {
        let rem: u64 = to.wrapping_sub(from);
        if rem < 16 {
            find_byte2_near(buf, from, to, a, b)
        } else {
            let mid_to: u64 = if rem > FIND_MID_LIMIT {
                from.wrapping_add(FIND_MID_LIMIT)
            } else {
                to
            };
            let r: u64 = find_simd_prefix(buf, from, mid_to, a, b, b);
            if r == mid_to && mid_to < to {
                find_byte2_far(&buf[..to as usize], mid_to, a, b)
            } else {
                r
            }
        }
    };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

/// The offset of the first `a`, `b` or `c` in `buf[from..to]`, or `to` when there is none:
/// shares [[find_simd_prefix]] with [[std.bytes.find_byte2]], with [[find_byte3_near]] under 16
/// bytes and [[find_byte3_far]] past `FIND_MID_LIMIT`.
#[inline]
pub fn find_byte3(buf: &[u8], from: u64, to: u64, a: u8, b: u8, c: u8) -> u64 {
    assert!(from <= to && to <= buf.len() as u64);
    let result__: u64 = {
        let rem: u64 = to.wrapping_sub(from);
        if rem < 16 {
            find_byte3_near(buf, from, to, a, b, c)
        } else {
            let mid_to: u64 = if rem > FIND_MID_LIMIT {
                from.wrapping_add(FIND_MID_LIMIT)
            } else {
                to
            };
            let r: u64 = find_simd_prefix(buf, from, mid_to, a, b, c);
            if r == mid_to && mid_to < to {
                find_byte3_far(&buf[..to as usize], mid_to, a, b, c)
            } else {
                r
            }
        }
    };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

/// The offset of the first byte in `d[from..to]` that is not ASCII (`>= 128u8`), or `to`
/// when every byte is ASCII. Skips 256 bytes a step by OR-reducing eight 32-byte SIMD loads,
/// then 32-byte and 16-byte SIMD masks, an 8-byte SWAR word, and single bytes, so a step costs a
/// hit, not a byte. Never reads past `to`.
pub fn find_non_ascii(d: &[u8], from: u64, to: u64) -> u64 {
    assert!(from <= to && to <= d.len() as u64);
    let result__: u64 = 'body: {
        let n: u64 = to.wrapping_sub(from);
        let sub = &d[from as usize..to as usize];
        let mut at: u64 = 0;
        if sub.len() as u64 == n {
            if n >= 256 {
                let limit256: u64 = n.wrapping_sub(256);
                while at <= limit256 {
                    let v0: U8x32 = U8x32::load(sub, at as usize)
                        | U8x32::load(sub, at.wrapping_add(32) as usize);
                    let v1: U8x32 = U8x32::load(sub, at.wrapping_add(64) as usize)
                        | U8x32::load(sub, at.wrapping_add(96) as usize);
                    let v2: U8x32 = U8x32::load(sub, at.wrapping_add(128) as usize)
                        | U8x32::load(sub, at.wrapping_add(160) as usize);
                    let v3: U8x32 = U8x32::load(sub, at.wrapping_add(192) as usize)
                        | U8x32::load(sub, at.wrapping_add(224) as usize);
                    let hi: U8x32 = (v0 | v1) | (v2 | v3);
                    if hi.ge(U8x32::splat(128u8)).bitmask() != 0 {
                        break;
                    }
                    at = at.wrapping_add(256);
                }
                if at == n {
                    break 'body to;
                }
            }
            if n >= 64 {
                let limit64: u64 = n.wrapping_sub(64);
                while at <= limit64 {
                    let m0: u32 = U8x32::load(sub, at as usize)
                        .ge(U8x32::splat(128u8))
                        .bitmask();
                    let m1: u32 = U8x32::load(sub, at.wrapping_add(32) as usize)
                        .ge(U8x32::splat(128u8))
                        .bitmask();
                    let m: u64 = m0 as u64 | ((m1 as u64) << 32u64);
                    if m != 0 {
                        break 'body from
                            .wrapping_add(at)
                            .wrapping_add(m.trailing_zeros() as u64);
                    }
                    at = at.wrapping_add(64);
                }
                if at == n {
                    break 'body to;
                }
            }
            if n >= 32 && at <= n.wrapping_sub(32) {
                let m: u32 = U8x32::load(sub, at as usize)
                    .ge(U8x32::splat(128u8))
                    .bitmask();
                if m != 0 {
                    break 'body from
                        .wrapping_add(at)
                        .wrapping_add(m.trailing_zeros() as u32 as u64);
                }
                at = at.wrapping_add(32);
            }
            if n >= 16 && at <= n.wrapping_sub(16) {
                let m: u32 = U8x16::load(sub, at as usize)
                    .ge(U8x16::splat(128u8))
                    .bitmask();
                if m != 0 {
                    break 'body from
                        .wrapping_add(at)
                        .wrapping_add(m.trailing_zeros() as u32 as u64);
                }
                at = at.wrapping_add(16);
            }
            if n >= 8 && at <= n.wrapping_sub(8) {
                let h: u64 = load_u64_le(sub, at) & 0x8080_8080_8080_8080;
                if h != 0 {
                    break 'body from
                        .wrapping_add(at)
                        .wrapping_add(h.trailing_zeros() as u64 >> 3u64);
                }
                at = at.wrapping_add(8);
            }
            while at < n && sub[at as usize] < 128 {
                at = at.wrapping_add(1);
            }
        }
        from.wrapping_add(at)
    };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

/// Two distinct offsets `(k1, k2)` into `needle` for [[std.bytes.find]]: `k1` is its rarest byte
/// by [[BYTE_RANK]] (first on tie), and `k2` is the rarest offset holding a different byte value
/// (`needle[k2] != needle[k1]`) so needles with repeated punctuation such as `"status":500` never
/// probe the same byte twice. When every byte in `needle` is equal (e.g. `"aaaa"`), `k2` pairs
/// with the far end.
#[inline(always)]
pub fn find_pair_offsets(needle: &[u8]) -> (u64, u64) {
    assert!(needle.len() >= 2);
    let n: u64 = needle.len() as u64;
    let mut k1: u64 = 0;
    let mut c1: u8 = needle[0];
    let mut r1: u64 = BYTE_RANK[c1 as u64 as usize] as u64;
    let mut k2: u64 = n;
    let mut r2: u64 = 256;
    for i in 1..n {
        let b: u8 = needle[i as usize];
        let r: u64 = BYTE_RANK[b as u64 as usize] as u64;
        if r < r1 {
            k2 = k1;
            r2 = r1;
            k1 = i;
            c1 = b;
            r1 = r;
        } else if b != c1 && r < r2 {
            k2 = i;
            r2 = r;
        }
    }
    if k2 == n {
        k2 = n.wrapping_sub(1);
    }
    (k1, k2)
}

/// Bit `i` set where `d[at + i]` is `c`, for the 64 bytes at `at` (two 32-byte SIMD loads).
#[inline]
pub fn mask64(d: &[u8], at: u64, c: u8) -> u64 {
    assert!(at <= d.len() as u64 && (d.len() as u64).wrapping_sub(at) >= 64);
    let w = &d[at as usize..at.wrapping_add(64) as usize];
    let m0: u32 = U8x32::load(w, 0).eq(U8x32::splat(c)).bitmask();
    let m1: u32 = U8x32::load(w, 32).eq(U8x32::splat(c)).bitmask();
    m0 as u64 | ((m1 as u64) << 32u64)
}

/// `x` with its lowest set bit cleared (`blsr`); 0 stays 0, and needs no `@overflow(wrap)`.
#[inline]
const fn clear_lowest(x: u64) -> u64 {
    x & x.wrapping_sub(1)
}

#[cfg(test)]
mod tests {
    use super::find;

    /// Every branch by needle length, with few letters so that parts of the needle are everywhere.
    #[test]
    fn long_needles_are_found_where_a_plain_search_finds_them() {
        let mut seed = 11u64;
        let mut below = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        let mut hits = 0;
        for _ in 0..20_000 {
            let letters = 1 + below(4);
            let len = below(700);
            let d: Vec<u8> = (0..len).map(|_| b'a' + below(letters) as u8).collect();
            let m = below(40).min(len);
            let cut = below(len - m + 1);
            let mut n = d[cut as usize..(cut + m) as usize].to_vec();
            if m > 0 && below(2) == 0 {
                n[below(m) as usize] = b'a' + below(5) as u8;
            }
            let to = below(len + 1);
            let from = below(to + 1);
            let part = &d[from as usize..to as usize];
            let at = match n.len() {
                0 => Some(0),
                k => part.windows(k).position(|w| w == n),
            };
            hits += u32::from(at.is_some());
            let want = at.map_or(to, |i| from + i as u64);
            assert_eq!(find(&d, from, to, &n), want, "{d:?} {from} {to} {n:?}");
        }
        assert!(hits > 5_000);
    }
}
