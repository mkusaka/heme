//! Translated from `std.text`.
#[cfg(test)]
pub use crate::made::text_builder_tests as builder_tests;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/utf8.blood
#[inline]
pub fn is_term_hazard(c: u32) -> bool {
    if c.wrapping_sub(0x20) < 0x5f || c > 0x2069 {
        return false;
    }
    c <= 0x9f
        || c == 0x061c
        || c.wrapping_sub(0x200e) <= 1
        || c.wrapping_sub(0x2028) <= 6
        || c.wrapping_sub(0x2066) <= 3
}

// std/text/utf8.blood
pub fn term_hazard_at(bytes: &[u8], at: u64) -> Option<Decoded> {
    let b = *bytes.get(at as usize)?;
    if b < 0x80 {
        return (b < 0x20 || b == 0x7f).then_some(Decoded {
            c: u32::from(b),
            len: 1,
        });
    }
    if !matches!(b, 0xc2 | 0xd8 | 0xe2) {
        return None;
    }
    let d = rt::bytes::decode_utf8_at(bytes, at).ok()?;
    is_term_hazard(d.c).then_some(d)
}

// std/text/utf8.blood
pub fn escape_term_hazards(s: &str) -> Str {
    let bytes = s.as_bytes();
    let Some(mut i) = (0..bytes.len()).find(|&i| term_hazard_at(bytes, i as u64).is_some()) else {
        return Str::from(s);
    };
    let mut out = Str::with_capacity(bytes.len() + 8);
    let mut run = 0;
    while i < bytes.len() {
        if let Some(d) = term_hazard_at(bytes, i as u64) {
            if i > run {
                out.push_str(&s[run..i]);
            }
            match d.c {
                10 => out.push_str("\\n"),
                13 => out.push_str("\\r"),
                9 => out.push_str("\\t"),
                0 => out.push_str("\\0"),
                c if c < 0x80 => {
                    out.push_str("\\x");
                    push_hex_u64(&mut out, u64::from(c), 2);
                }
                c => {
                    out.push_str("\\u{");
                    push_hex_u64(&mut out, u64::from(c), 4);
                    out.push_str("}");
                }
            }
            i += d.len as usize;
            run = i;
        } else {
            i += 1;
        }
    }
    if run < bytes.len() {
        out.push_str(&s[run..]);
    }
    out
}

/// `std.text.Char`.
#[inline]
pub const fn Char(v: u32) -> u32 {
    assert!(v < 1114112 && (v < 55296 || v > 57343), "std.text.Char");
    v
}

// std/text/case.blood
/// `s` with every ASCII `A`..`Z` folded to its lowercase form and every other byte (including
/// every non-ASCII UTF-8 byte) copied unchanged: `"CAFÉ"` is `"cafÉ"` and `"日本語"` is `"日本語"`.
/// Keeps `<= 23`-byte results inline in SSO; longer strings allocate once when any byte changes.
pub fn ascii_lower_str(s: &str) -> Str {
    rt::ascii_case_str(s, false)
}

// std/text/case.blood
/// `s` with every ASCII `a`..`z` folded to its uppercase form and every other byte (including
/// every non-ASCII UTF-8 byte) copied unchanged: `"café"` is `"CAFé"` and `"日本語"` is `"日本語"`.
/// Symmetric with [[std.text.ascii_lower_str]]: keeps `<= 23`-byte results inline in SSO, and
/// allocates once for longer strings when any byte changes.
pub fn ascii_upper_str(s: &str) -> Str {
    rt::ascii_case_str(s, true)
}

// std/text/case.blood
pub fn camel_case(name: &str, sep: u8) -> Str {
    let sb = name.as_bytes();
    let n0: u64 = sb.len() as u64;
    if n0 == 0 {
        return Str::new();
    }
    let ascii_sep: bool = sep < 128;
    // Keep <= 23-byte pure-ASCII outputs (with ASCII `sep`) inline via raw_str_view (which copies
    // into an owned str, 0 allocs); on non-ASCII or expansion past 23 bytes, copy tmp[0..w] and resume.
    // Keep <= 23-byte pure-ASCII outputs (with ASCII `sep`) inline via raw_str_view (which copies
    // into an owned str, 0 allocs); on non-ASCII or expansion past 23 bytes, copy tmp[0..w] and resume.
    let mut at: u64 = 0;
    let mut out: Bytes = if ascii_sep && n0 <= 23 {
        let mut tmp: [u8; 24] = [0u8; 24];
        let mut w: u64 = 0;
        while at < n0 {
            let b: u8 = sb[at as usize];
            if b == b'_' {
                if w >= 23 {
                    break;
                }
                tmp[w as usize] = sep;
                w += 1;
                at += 1;
            } else if rt::text::is_ascii_upper(b) {
                if at != 0 {
                    if w + 2 > 23 {
                        break;
                    }
                    tmp[w as usize] = sep;
                    tmp[(w + 1) as usize] = b + 32;
                    w += 2;
                    at += 1;
                } else {
                    tmp[0] = b + 32;
                    w = 1;
                    at = 1;
                }
            } else if b < 128 {
                if w >= 23 {
                    break;
                }
                tmp[w as usize] = b;
                w += 1;
                at += 1;
            } else {
                break;
            }
        }
        if at == n0 {
            return Str::from(rt::raw_str_view(&tmp[..w as usize]));
        }
        let mut spilled: Bytes = Bytes::with_capacity((n0 * 2 + 8) as usize);
        rt::push_bytes(&mut spilled, &tmp[..w as usize]);
        spilled
    } else {
        Bytes::with_capacity((n0 + 8) as usize)
    };
    while at < n0 {
        let next: u64 = rt::camel_plain_end(sb, at, n0);
        if next > at {
            rt::push_bytes(&mut out, &sb[at as usize..next as usize]);
            at = next;
            if at >= n0 {
                break;
            }
        }
        let b: u8 = sb[at as usize];
        if b == b'_' {
            if ascii_sep {
                rt::push_byte(&mut out, sep);
            } else {
                let _ = rt::bytes::bytes_::push_scalar(&mut out, sep as u32);
            }
            at = at + 1;
        } else if rt::text::is_ascii_upper(b) {
            if at != 0 {
                if ascii_sep {
                    rt::push_byte(&mut out, sep);
                } else {
                    let _ = rt::bytes::bytes_::push_scalar(&mut out, sep as u32);
                }
            }
            rt::push_byte(&mut out, b + 32);
            at = at + 1;
        } else {
            let d: Decoded = rt::decode_char_lossy(name, at);
            rt::bytes::bytes_::push_scalar(&mut out, d.c);
            at = at + d.len;
        }
    }
    let n: u64 = out.len() as u64;
    rt::text_into_str(out, n)
}

// std/text/utf8.blood
/// How many scalars `s` holds. Linear in its length.
pub fn char_count(s: &str) -> u64 {
    let b = s.as_bytes();
    let n: u64 = b.len() as u64;
    let mut cont: u64 = 0;
    let mut i: u64 = 0;
    if b.len() as u64 == n {
        // Accumulate 4 independent 32-byte lane counters (128 B/iter) for up to 63 iterations
        // (8,064 B), so summing all four lanes stays <= 252 <= 255 before one horizontal flush.
        // Counted `for`-range loops and widening shifts keep `char_count` total for laws.
        // Accumulate 4 independent 32-byte lane counters (128 B/iter) for up to 63 iterations
        // (8,064 B), so summing all four lanes stays <= 252 <= 255 before one horizontal flush.
        // Counted `for`-range loops and widening shifts keep `char_count` total for laws.
        if n >= 512 {
            let lim128: u64 = n.wrapping_sub(128);
            let chunks: u64 = (n.wrapping_sub(1) / 8064).wrapping_add(1);
            for _ in 0u64..chunks {
                if i > lim128 {
                    break;
                }
                let mut acc0: U8x32 = U8x32::splat(0);
                let mut acc1: U8x32 = U8x32::splat(0);
                let mut acc2: U8x32 = U8x32::splat(0);
                let mut acc3: U8x32 = U8x32::splat(0);
                for _ in 0u64..63 {
                    if i > lim128 {
                        break;
                    }
                    let w0_: &[_; 128] = rt::window(b, i);
                    acc0 = rt::acc_cont32(acc0, U8x32::load(w0_, 0));
                    acc1 = rt::acc_cont32(acc1, U8x32::load(w0_, 32));
                    acc2 = rt::acc_cont32(acc2, U8x32::load(w0_, 64));
                    acc3 = rt::acc_cont32(acc3, U8x32::load(w0_, 96));
                    i = i.wrapping_add(128);
                }
                cont = cont.wrapping_add(rt::sum_u8x32((acc0 + acc1) + (acc2 + acc3)));
            }
            if i == n {
                return n.wrapping_sub(cont);
            }
        }
        if n >= 64 {
            let lim64: u64 = n.wrapping_sub(64);
            for _ in 0u64..7 {
                if i > lim64 {
                    break;
                }
                let w1_: &[_; 64] = rt::window(b, i);
                cont = cont.wrapping_add(rt::count_cont_pair32(
                    U8x32::load(w1_, 0),
                    U8x32::load(w1_, 32),
                ));
                i = i.wrapping_add(64);
            }
            if i == n {
                return n.wrapping_sub(cont);
            }
        }
        if n >= 32 {
            let lim32: u64 = n.wrapping_sub(32);
            if i <= lim32 {
                cont = cont.wrapping_add(
                    (rt::cont_mask32(U8x32::load(b, i as usize)) as u64).count_ones() as u64,
                );
                i = i.wrapping_add(32);
                if i == n {
                    return n.wrapping_sub(cont);
                }
            }
            cont = cont.wrapping_add(
                (rt::cont_mask32(U8x32::load(b, lim32 as usize)) as u64)
                    .wrapping_shr(i.wrapping_sub(lim32) as u32)
                    .count_ones() as u64,
            );
            return n.wrapping_sub(cont);
        }
        if n >= 16 {
            cont = (rt::cont_mask16(U8x16::load(b, 0)) as u64).count_ones() as u64;
            if n > 16 {
                let lim16: u64 = n.wrapping_sub(16);
                cont = cont.wrapping_add(
                    (rt::cont_mask16(U8x16::load(b, lim16 as usize)) as u64)
                        .wrapping_shr(32u64.wrapping_sub(n) as u32)
                        .count_ones() as u64,
                );
            }
            return n.wrapping_sub(cont);
        }
        if n >= 8 {
            let w0: u64 = load_u64_le(b, 0);
            cont = (((w0 >> 1u64) & !w0) & 0x4040_4040_4040_4040).count_ones() as u64;
            if n > 8 {
                let w1: u64 = load_u64_le(b, n.wrapping_sub(8));
                let m1: u64 = ((w1 >> 1u64) & !w1) & 0x4040_4040_4040_4040;
                cont = cont.wrapping_add(
                    m1.wrapping_shr((16u64.wrapping_sub(n) << 3u64) as u32)
                        .count_ones() as u64,
                );
            }
            return n.wrapping_sub(cont);
        }
        for k in 0u64..n {
            if (b[k as usize] & 192) == 128 {
                cont = cont.wrapping_add(1);
            }
        }
    }
    n.wrapping_sub(cont)
}

// std/text/utf8.blood
/// Each `(byte_offset, scalar)` pair of `s` in order, without copying or allocating. Borrows `s`
/// as `view str` like [[std.text.chars]], so `s` stays readable and must outlive the cursor (and
/// must begin on a UTF-8 boundary when coerced from `str`). Each offset is the UTF-8 byte boundary
/// where that scalar starts.
pub fn char_indices(s: &str) -> CharIndices<'_> {
    CharIndices { s, at: 0 }
}

// std/unicode.blood
/// The start of the scalar that ends at byte `at`, which must be a boundary after the start.
pub fn char_start_before(s: &str, at: u64) -> u64 {
    assert!(at > 0 && at <= s.len() as u64 && rt::text::is_char_boundary(s, at));
    {
        let mut i: u64 = at - 1;
        loop {
            if i == 0 || (s.as_bytes()[i as usize] & 192) != 128 {
                break i;
            } else {
                {
                    i = i - 1;
                    continue;
                };
            }
        }
    }
}

// std/unicode.blood
/// The terminal cells `c` takes on its own: 2 for East Asian Wide and Fullwidth scalars and
/// default-emoji-presentation emoji, 0 for combining marks, controls, zero-width joiners and
/// selectors, Hangul Jamo medial vowels and trailing consonants (U+1160..U+11FF, U+D7B0..U+D7FF),
/// and format characters except visible-width ones (U+00AD soft hyphen and Arabic/Syriac/Kaithi
/// prepended format signs, which take 1), 1 for everything else (Ambiguous counts as narrow).
#[inline]
pub const fn char_width(c: u32) -> u64 {
    if c >= 32 && c < 127 {
        1
    } else if c < 128 {
        0
    } else {
        rt::grapheme_record(c) & 3
    }
}

// std/text/utf8.blood
/// The scalars of `s`, in order, one decode a step: `for c: u32 in s.chars() { .. }` walks them
/// without copying `s`, yielding [[std.text.char_count]] scalars. Matches [[std.text.words_views]]
/// by borrowing `s` as `view str`, so `s` stays readable and must outlive the cursor (and must
/// begin on a UTF-8 boundary when coerced from `str`). Its items are `std.text.Char`, but a `for`
/// binder has to name the base: naming the refined type needs a proof walking an `std.Iter` can't
/// make yet, so each step rebuilds it with `Char(c)`.
pub fn chars(s: &str) -> Chars<'_> {
    Chars { s, at: 0 }
}

// std/unicode.blood
/// The grapheme cluster that starts at byte `at`, a scalar boundary before the end: one pass
/// over its scalars and the one after it, one table lookup each.
#[inline]
pub fn cluster_at(s: &str, at: u64) -> Cluster {
    rt::text::cluster_bounded(s, at, s.len() as u64)
}

// std/unicode.blood
/// The grapheme cluster that starts at byte `at` and stops strictly at byte `limit` (clamped
/// to `s.len`), never including scalars past `limit` in its width. Invalid/truncated UTF-8 is
/// decoded lossily without trapping, matching `cluster_at`.
pub fn cluster_bounded(s: &str, at: u64, limit: u64) -> Cluster {
    let lim: u64 = if limit > s.len() as u64 {
        s.len() as u64
    } else {
        limit
    };
    if at >= lim {
        return Cluster { end: lim, width: 0 };
    }
    let b0: u8 = s.as_bytes()[at as usize];
    if b0 < 128 {
        if b0 >= 32 && b0 < 127 {
            if at.wrapping_add(1) >= lim || s.as_bytes()[at.wrapping_add(1) as usize] < 128 {
                return Cluster {
                    end: at.wrapping_add(1),
                    width: 1,
                };
            }
        } else if b0 == 13 {
            return Cluster {
                end: if at.wrapping_add(1) < lim && s.as_bytes()[at.wrapping_add(1) as usize] == 10
                {
                    at.wrapping_add(2)
                } else {
                    at.wrapping_add(1)
                },
                width: 0,
            };
        } else {
            return Cluster {
                end: at.wrapping_add(1),
                width: 0,
            };
        }
    }
    rt::cluster_bounded_slow(s, at, lim)
}

// std/unicode.blood
/// The cluster that starts at byte `at` with its end cut at `limit`, for measuring a byte range
/// of a longer text: a cluster that runs past `limit` keeps its full width. Printable ASCII on its
/// own is one cell without the cluster lookup.
#[inline]
pub fn cluster_in(s: &str, at: u64, limit: u64) -> Cluster {
    assert!(at < limit && limit <= s.len() as u64 && rt::text::is_char_boundary(s, at));
    let b: u8 = s.as_bytes()[at as usize];
    if b >= 32
        && b < 127
        && (at.wrapping_add(1) >= s.len() as u64 || s.as_bytes()[at.wrapping_add(1) as usize] < 128)
    {
        Cluster {
            end: at.wrapping_add(1),
            width: 1,
        }
    } else {
        let c: Cluster = rt::text::cluster_at(s, at);
        Cluster {
            end: if c.end > limit { limit } else { c.end },
            width: c.width,
        }
    }
}

// std/text.blood
/// Byte order, which is code point order for UTF-8: `cmp("Z", "a")` is `Less` and a prefix sorts
/// first. Zero heap allocs, and every load is pure, so a `par_map` worker may call it.
///
/// Two overlapping word windows decide lengths up to 16 bytes (eight at 0 and `len - 8` for
/// 8..=16, four at 0 and `len - 4` for 4..=7, and left-to-right bytes for 1..=3). Longer strings
/// tail-call [[cmp_long]]. No `@budget` on this entry so the tail call stays heap-deadline-free
/// (matching `Hash`/`Eq for str` in `std/num.blood`); [[cmp_long]] carries
/// `@budget(max_heap_allocs: 0)` (proven heap-clean, zero TLS ops) and `std/text_tests.blood`
/// checks `cmp` under a zero-heap budget.
pub fn cmp(a: &str, b: &str) -> Ordering {
    let al: u64 = a.len() as u64;
    let bl: u64 = b.len() as u64;
    let n: u64 = if al < bl { al } else { bl };
    if n >= 8 {
        if n > 16 {
            return rt::cmp_long(a, b, al, bl, n);
        }
        let x: u64 = load_u64_le(a.as_bytes(), 0);
        let y: u64 = load_u64_le(b.as_bytes(), 0);
        if x != y {
            return if x.swap_bytes() < y.swap_bytes() {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        let xt: u64 = load_u64_le(a.as_bytes(), n.wrapping_sub(8));
        let yt: u64 = load_u64_le(b.as_bytes(), n.wrapping_sub(8));
        if xt != yt {
            return if xt.swap_bytes() < yt.swap_bytes() {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
    } else if n >= 4 {
        let x: u32 = load_u32_le(a.as_bytes(), 0);
        let y: u32 = load_u32_le(b.as_bytes(), 0);
        if x != y {
            return if x.swap_bytes() < y.swap_bytes() {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        let xt: u32 = load_u32_le(a.as_bytes(), n.wrapping_sub(4));
        let yt: u32 = load_u32_le(b.as_bytes(), n.wrapping_sub(4));
        if xt != yt {
            return if xt.swap_bytes() < yt.swap_bytes() {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
    } else if n != 0 {
        let x: u8 = a.as_bytes()[0];
        let y: u8 = b.as_bytes()[0];
        if x != y {
            return if x < y {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        if n > 1 {
            let xm: u8 = a.as_bytes()[1];
            let ym: u8 = b.as_bytes()[1];
            if xm != ym {
                return if xm < ym {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            if n == 3 {
                let xt: u8 = a.as_bytes()[2];
                let yt: u8 = b.as_bytes()[2];
                if xt != yt {
                    return if xt < yt {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    };
                }
            }
        }
    }
    if al < bl {
        Ordering::Less
    } else if al > bl {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

// std/text/ops.blood
/// The widest cell of each column over `rows`, in scalars: the `widths` `push_row` takes.
pub fn column_widths(rows: &Vec<Vec<Str>>) -> Vec<u64> {
    let rlen: u64 = rows.len() as u64;
    let init_cap: u64 = if rlen > 0 { rows[0].len() as u64 } else { 0 };
    let mut widths: Vec<u64> = Vec::with_capacity(init_cap as usize);
    for r in 0u64..rlen {
        let clen: u64 = rows[r as usize].len() as u64;
        let wlen: u64 = widths.len() as u64;
        if clen <= wlen {
            for i in 0u64..clen {
                let w: u64 = rt::text::char_count(&rows[r as usize][i as usize]);
                if w > widths[i as usize] {
                    widths[i as usize] = w;
                }
            }
        } else {
            for i in 0u64..wlen {
                let w: u64 = rt::text::char_count(&rows[r as usize][i as usize]);
                if w > widths[i as usize] {
                    widths[i as usize] = w;
                }
            }
            for i in wlen..clen {
                widths.push(rt::text::char_count(&rows[r as usize][i as usize]));
            }
        }
    }
    widths
}

// std/text.blood
#[inline]
pub fn contains(s: &str, needle: &str) -> bool {
    let m: u64 = needle.len() as u64;
    if m == 0 {
        return true;
    }
    let n: u64 = s.len() as u64;
    if m > n {
        return false;
    }
    if m == n {
        return s == needle;
    }
    let hay = s.as_bytes();
    let nd = needle.as_bytes();
    rt::find_in_slice(hay, nd) < n
}

// std/text.blood
/// Non-overlapping occurrences of `needle` in `s`, left to right (`count("aaa", "aa")` is 1).
/// An empty `needle` gives 0, matching `split` and `replace`.
pub fn count(s: &str, needle: &str) -> u64 {
    if needle.is_empty() || needle.len() > s.len() {
        0
    } else if needle.len() == 1 {
        rt::bytes::count_byte(s.as_bytes(), needle.as_bytes()[0])
    } else if needle.len() == 2 && needle.as_bytes()[0] != needle.as_bytes()[1] {
        rt::count_distinct_pair(s.as_bytes(), needle.as_bytes()[0], needle.as_bytes()[1])
    } else {
        {
            let (mut start, mut n): (u64, u64) = (0, 0);
            loop {
                if let Some(at) = rt::text::find_sub_in(s, start, s.len() as u64, needle) {
                    {
                        (start, n) = (at + needle.len() as u64, n + 1);
                        continue;
                    };
                } else {
                    break n;
                }
            }
        }
    }
}

// std/text.blood
/// Damerau-Levenshtein distance under optimal string alignment: the fewest insertions, deletions,
/// substitutions and adjacent transpositions that turn `a` into `b`, or `.None` when that
/// distance is above `cap` (every caller ranks suggestions, so a distance past the budget is a
/// "not close" answer rather than a number). `--depht` is one slip from `--depth`, where plain
/// Levenshtein charges two.
///
/// Bytes are compared, not scalars: names and flags are ASCII in practice, and a ranking caller
/// never needs grapheme-aware cost. `cap <= 1` runs in linear time with zero heap allocations;
/// larger caps run banded optimal-string-alignment DP over `|i - j| <= cap` in
/// `O(a.len * min(cap, b.len))` time and `O(b.len)` memory, exiting early once a row exceeds `cap`.
pub fn damerau_levenshtein(a: &str, b: &str, cap: u64) -> Option<u64> {
    let n: u64 = a.len() as u64;
    let m: u64 = b.len() as u64;
    if n == 0 {
        return if m <= cap { Some(m) } else { None };
    }
    if m == 0 {
        return if n <= cap { Some(n) } else { None };
    }
    let diff: u64 = if n > m { n - m } else { m - n };
    if diff > cap {
        return None;
    }
    if n == m && a == b {
        return Some(0);
    }
    if cap == 0 {
        return None;
    }
    if cap == 1 {
        return rt::damerau_one(a.as_bytes(), b.as_bytes());
    }
    let max_len: u64 = if n > m { n } else { m };
    let eff_cap: u64 = if cap < max_len { cap } else { max_len };
    let inf: u64 = eff_cap + 1;
    let width: u64 = m + 1;
    let mut prev2: Vec<u64> = vec![inf; width as usize];
    let mut prev: Vec<u64> = vec![inf; width as usize];
    let mut cur: Vec<u64> = vec![inf; width as usize];
    let init_hi: u64 = if eff_cap < m { eff_cap } else { m };
    let mut j: u64 = 0;
    while j <= init_hi {
        prev[j as usize] = j;
        j += 1;
    }
    let mut i: u64 = 1;
    while i <= n {
        let lo: u64 = if i > eff_cap { i - eff_cap } else { 1 };
        let hi: u64 = if i <= m && m - i >= eff_cap {
            i + eff_cap
        } else {
            m
        };
        cur[(lo - 1) as usize] = if lo == 1 { i } else { inf };
        if hi < m {
            cur[(hi + 1) as usize] = inf;
        }
        let mut row_min: u64 = cur[(lo - 1) as usize];
        let ai: u8 = a.as_bytes()[(i - 1) as usize];
        let mut c: u64 = lo;
        while c <= hi {
            let cost: u64 = if ai == b.as_bytes()[(c - 1) as usize] {
                0
            } else {
                1
            };
            let mut d: u64 = prev[(c - 1) as usize] + cost;
            if prev[c as usize] + 1 < d {
                d = prev[c as usize] + 1;
            }
            if cur[(c - 1) as usize] + 1 < d {
                d = cur[(c - 1) as usize] + 1;
            }
            if i > 1
                && c > 1
                && ai == b.as_bytes()[(c - 2) as usize]
                && a.as_bytes()[(i - 2) as usize] == b.as_bytes()[(c - 1) as usize]
            {
                if prev2[(c - 2) as usize] + 1 < d {
                    d = prev2[(c - 2) as usize] + 1;
                }
            }
            cur[c as usize] = d;
            if d < row_min {
                row_min = d;
            }
            c += 1;
        }
        if row_min > eff_cap {
            return None;
        }
        let held: Vec<u64> = prev2;
        prev2 = prev;
        prev = cur;
        cur = held;
        i += 1;
    }
    if prev[m as usize] <= eff_cap {
        Some(prev[m as usize])
    } else {
        None
    }
}

// std/text/fmt.blood
/// The number of decimal digits of `x`, including one for zero.
#[inline(always)]
pub fn decimal_len(x: u64) -> u64 {
    let t: u64 = 64u64
        .wrapping_sub((x | 1).leading_zeros() as u64)
        .wrapping_mul(1233)
        >> 12;
    t.wrapping_add(1)
        .wrapping_sub(if x < rt::DEC_POW10[t as usize] { 1 } else { 0 })
}

// std/text/utf8.blood
/// Reads the character at byte `at`: `c` is its code point and `len` its length in bytes, so the
/// next one starts at `at + len`.
#[inline]
pub fn decode_char(s: &str, at: u64) -> Decoded {
    assert!(at < s.len() as u64 && rt::text::is_char_boundary(s, at));
    rt::decode_char_lossy_to(s, at, s.len() as u64)
}

// std/text/utf8.blood
/// Like [[std.text.decode_char]], but stops strictly at byte `limit` (clamped to `s.len`),
/// never reading bytes at or past `limit`, and decodes stray continuation bytes or truncated
/// trailing sequences lossily without trapping. Returns `len == 0` (`U+FFFD`) when `at >= limit`.
#[inline]
pub fn decode_char_bounded(s: &str, at: u64, limit: u64) -> Decoded {
    let lim: u64 = if limit > s.len() as u64 {
        s.len() as u64
    } else {
        limit
    };
    if at >= lim {
        Decoded {
            c: rt::text::Char(65533),
            len: 0,
        }
    } else {
        rt::decode_char_lossy_to(s, at, lim)
    }
}

// std/unicode.blood
/// Whether `a` and `b` are equal scalar by scalar after `fold_char`.
pub fn eq_fold(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let na: u64 = ab.len() as u64;
    let nb: u64 = bb.len() as u64;
    let min_len: u64 = if na < nb { na } else { nb };
    if min_len == 0 {
        return na == nb;
    }
    if ab.len() as u64 != na || bb.len() as u64 != nb {
        return false;
    }
    if min_len < 16 {
        if min_len >= 8 {
            let x0: u64 = load_u64_le(ab, 0);
            let y0: u64 = load_u64_le(bb, 0);
            let x1: u64 = load_u64_le(ab, min_len.wrapping_sub(8));
            let y1: u64 = load_u64_le(bb, min_len.wrapping_sub(8));
            if ((x0 | y0 | x1 | y1) & 0x8080_8080_8080_8080) == 0 {
                return na == nb && rt::eq_icase_u64(x0, y0) && rt::eq_icase_u64(x1, y1);
            }
        } else if min_len >= 4 {
            let x0: u64 = load_u32_le(ab, 0) as u64
                | ((load_u32_le(ab, min_len.wrapping_sub(4)) as u64) << 32u64);
            let y0: u64 = load_u32_le(bb, 0) as u64
                | ((load_u32_le(bb, min_len.wrapping_sub(4)) as u64) << 32u64);
            if ((x0 | y0) & 0x8080_8080_8080_8080) == 0 {
                return na == nb && rt::eq_icase_u64(x0, y0);
            }
        } else {
            let x0: u8 = ab[0];
            let y0: u8 = bb[0];
            let x1: u8 = ab[(min_len >> 1u64) as usize];
            let y1: u8 = bb[(min_len >> 1u64) as usize];
            let x2: u8 = ab[min_len.wrapping_sub(1) as usize];
            let y2: u8 = bb[min_len.wrapping_sub(1) as usize];
            if (x0 | y0 | x1 | y1 | x2 | y2) < 128 {
                return na == nb
                    && rt::eq_icase_u8(x0, y0)
                    && rt::eq_icase_u8(x1, y1)
                    && rt::eq_icase_u8(x2, y2);
            }
        }
        return rt::eq_fold_slow(a, b, 0);
    }
    if min_len < 32 {
        let v80: U8x16 = U8x16::splat(128);
        let va0: U8x16 = U8x16::load(ab, 0);
        let vb0: U8x16 = U8x16::load(bb, 0);
        let hi0: U8x16 = va0 | vb0;
        if !(rt::diff_icase_vec16(va0, vb0) | (hi0 & v80))
            .eq(U8x16::splat(0u8))
            .all()
        {
            return hi0.ge(v80).any() && rt::eq_fold_slow(a, b, 0);
        }
        if min_len == 16 {
            return na == nb;
        }
        let va1: U8x16 = U8x16::load(ab, min_len.wrapping_sub(16) as usize);
        let vb1: U8x16 = U8x16::load(bb, min_len.wrapping_sub(16) as usize);
        let hi1: U8x16 = va1 | vb1;
        if (rt::diff_icase_vec16(va1, vb1) | (hi1 & v80))
            .eq(U8x16::splat(0u8))
            .all()
        {
            return na == nb;
        }
        return hi1.ge(v80).any() && rt::eq_fold_slow(a, b, 16);
    }
    let v80: U8x32 = U8x32::splat(128);
    let st0: u8 = rt::fold_eq32(ab, bb, 0, v80);
    if st0 != 0 {
        return st0 != 1 && rt::eq_fold_slow(a, b, 0);
    }
    if min_len == 32 {
        return na == nb;
    }
    let mut i: u64 = 32;
    if min_len >= 96 {
        let lim64: u64 = min_len.wrapping_sub(64);
        while i <= lim64 {
            let w2_: &[_; 64] = rt::window(ab, i);
            let va0: U8x32 = U8x32::load(w2_, 0);
            let w3_: &[_; 64] = rt::window(bb, i);
            let vb0: U8x32 = U8x32::load(w3_, 0);
            let va1: U8x32 = U8x32::load(w2_, 32);
            let vb1: U8x32 = U8x32::load(w3_, 32);
            let hi: U8x32 = (va0 | vb0) | (va1 | vb1);
            if !((rt::diff_icase_vec32(va0, vb0) | rt::diff_icase_vec32(va1, vb1)) | (hi & v80))
                .eq(U8x32::splat(0u8))
                .all()
            {
                return hi.ge(v80).any() && rt::eq_fold_slow(a, b, i);
            }
            i = i.wrapping_add(64);
        }
    }
    if min_len.wrapping_sub(i) > 32 {
        let st: u8 = rt::fold_eq32(ab, bb, i, v80);
        if st != 0 {
            return st != 1 && rt::eq_fold_slow(a, b, i);
        }
        i = i.wrapping_add(32);
    }
    if i == min_len {
        return na == nb;
    }
    let stt: u8 = rt::fold_eq32(ab, bb, min_len.wrapping_sub(32), v80);
    if stt == 0 {
        na == nb
    } else {
        stt != 1 && rt::eq_fold_slow(a, b, i)
    }
}

// std/text.blood
pub fn find(s: &str, needle: &str) -> Result<u64, NotFound> {
    rt::text::find_from(s, needle, 0)
}

// std/text.blood
/// First byte offset at or after `from` where `pred` holds, or `None`. Walks UTF-8 bytes, not
/// Unicode scalars.
pub fn find_byte_from(s: &str, from: u64, mut pred: impl FnMut(u8) -> bool) -> Option<u64> {
    {
        let mut i: u64 = from;
        loop {
            if i >= s.len() as u64 {
                break None;
            } else if pred(s.as_bytes()[i as usize]) {
                break Some(i);
            } else {
                {
                    i = i + 1;
                    continue;
                };
            }
        }
    }
}

// std/text/ops.blood
/// The offset of the first `c` in `s[from..to]`, or `to` when there is none: [[std.bytes.find_byte]]
/// over the same bytes, so `str` and `[u8]` share one 64-byte vector search.
#[inline]
pub fn find_byte_in(s: &str, from: u64, to: u64, c: u8) -> u64 {
    assert!(from <= to && to <= s.len() as u64);
    let result__: u64 = {
        let b = s.as_bytes();
        rt::bytes::find_byte(b, from, to, c)
    };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

// std/text/case.blood
/// The offset of the first `needle` in `s` at or after byte `from`, ignoring ASCII case.
pub fn find_fold_from(s: &str, needle: &str, from: u64) -> Result<u64, NotFound> {
    let n: u64 = s.len() as u64;
    let m: u64 = needle.len() as u64;
    if from > n || m > n.wrapping_sub(from) {
        return Err(NotFound {});
    }
    if m == 0 {
        return Ok(from);
    }
    let src = s.as_bytes();
    let nb = needle.as_bytes();
    let f0: u8 = nb[0].to_ascii_lowercase();
    let is_alpha: bool = rt::text::is_ascii_lower(f0);
    let limit: u64 = n.wrapping_sub(m).wrapping_add(1);
    if m == 1 {
        let pos: u64 = if is_alpha {
            rt::find_fold_alpha(src, from, limit, f0)
        } else {
            rt::bytes::find_byte(src, from, limit, f0)
        };
        if pos < limit {
            return Ok(pos);
        } else {
            return Err(NotFound {});
        }
    }
    let tail_off: u64 = m.wrapping_sub(1);
    let flast: u8 = nb[tail_off as usize].to_ascii_lowercase();
    let m0: u8 = if is_alpha { 32 } else { 0 };
    let mt: u8 = if rt::text::is_ascii_lower(flast) {
        32
    } else {
        0
    };
    let mut at: u64 = from;
    while at < limit {
        let pos: u64 = if (is_alpha || at > from) && limit.wrapping_sub(at) >= 64 {
            rt::find_fold_pair(src, at, limit, tail_off, f0, m0, flast, mt)
        } else if is_alpha {
            rt::find_fold_alpha(src, at, limit, f0)
        } else {
            rt::bytes::find_byte(src, at, limit, f0)
        };
        if pos >= limit {
            return Err(NotFound {});
        }
        if src[pos.wrapping_add(tail_off) as usize].to_ascii_lowercase() == flast
            && rt::matches_fold_at(src, pos, nb, m)
        {
            return Ok(pos);
        }
        at = pos.wrapping_add(1);
    }
    Err(NotFound {})
}

// std/text.blood
/// The offset of the first `needle` in `s` at or after byte `from`. Every needle, not just the
/// one-byte line, field and byte split, is found by [[find_sub_in]]: its first byte goes eight
/// bytes a step ([[find_byte_in]]), where the old loop made one `matches_at` call a byte.
pub fn find_from(s: &str, needle: &str, from: u64) -> Result<u64, NotFound> {
    if from > s.len() as u64 {
        Err(NotFound {})
    } else {
        Ok(
            match rt::text::find_sub_in(s, from, s.len() as u64, needle) {
                Some(v) => v,
                None => return Err(NotFound {}),
            },
        )
    }
}

// std/text/ops.blood
/// The offset of the first `needle` inside `s[from..to]`, or `std.Option.None` when it does not fit
/// or does not occur: [[std.bytes.find]] over the same bytes, which scans for the needle's two
/// rarest bytes at their distance apart (`BYTE_RANK`) and compares the whole needle only there. An
/// empty `needle` is found at `from`.
pub fn find_sub_in(s: &str, from: u64, to: u64, needle: &str) -> Option<u64> {
    assert!(from <= to && to <= s.len() as u64);
    let m: u64 = needle.len() as u64;
    if m == 0 {
        return Some(from);
    }
    let rem: u64 = to - from;
    if m > rem {
        return None;
    }
    let hay = s.as_bytes();
    let nd = needle.as_bytes();
    let hit: u64 = rt::find_in_slice(&hay[from as usize..to as usize], nd);
    if hit < rem { Some(from + hit) } else { None }
}

// std/text/utf8.blood
/// The largest byte offset at or before `at` that starts a scalar, or `s.len` when `at` is past
/// the end: `"€x".floor_char_boundary(2)` is 0 and `(3)` is 3, so
/// `s[0..s.floor_char_boundary(at)]` is valid UTF-8 for every `at`.
pub fn floor_char_boundary(s: &str, at: u64) -> u64 {
    let lim: u64 = if at < s.len() as u64 {
        at
    } else {
        s.len() as u64
    };
    {
        let mut i: u64 = lim;
        loop {
            if i == 0 || rt::text::is_char_boundary(s, i) {
                break i;
            } else {
                {
                    i = i - 1;
                    continue;
                };
            }
        }
    }
}

// std/text/float.blood
/// `x` as an owned `str` at `f32` width with exactly `decimals` digits after the point: the
/// `f32` value is widened to `f64` exactly first, so `fmt_f32_fixed(0.1f32, 3)` is `0.100` (the
/// `f32`'s true value) and the rounding is [[std.text.fmt_f64_fixed]]'s. `decimals` above 18 is
/// clamped to 18.
pub fn fmt_f32_fixed(x: f32, decimals: u64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_f32(&mut out, x, rt::fixed_decimals(decimals));
    out
}

// std/text/float.blood
/// `x` as an owned `str` at `f32` width with exactly `decimals` digits after the point, rounding
/// ties to even: the `f32` value is widened to `f64` exactly first, and the rounding is
/// [[std.text.fmt_f64_fixed_ties_even]]'s. `decimals` above 18 is clamped to 18.
pub fn fmt_f32_fixed_ties_even(x: f32, decimals: u64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_f32_ties_even(&mut out, x, rt::fixed_decimals(decimals));
    out
}

// std/text/float.blood
/// `x` as an owned `str` at `f32` width in scientific notation `d.ddde±dd`: the `f32` value is
/// widened to `f64` exactly first, so `fmt_f32_sci(0.1f32, 2)` is `1.00e-01` (and at `10`
/// decimals `1.0000000149e-01`, the `f32`'s true value) and the rounding is
/// [[std.text.fmt_f64_sci]]'s. `decimals` above 18 is clamped to 18.
pub fn fmt_f32_sci(x: f32, decimals: u64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_f32_sci(&mut out, x, rt::fixed_decimals(decimals));
    out
}

// std/text/float.blood
/// `x` as an owned `str` with exactly `decimals` digits after the point (no point and no digits
/// when 0), the rounding half away from zero: `fmt_f64_fixed(2.0 / 3.0, 2)` is `0.67`, `-0.0`
/// keeps its sign, and NaN and the infinities print `NaN`, `inf` and `-inf`. `decimals` above 18
/// is clamped to 18.
pub fn fmt_f64_fixed(x: f64, decimals: u64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_f64(&mut out, x, rt::fixed_decimals(decimals));
    out
}

// std/text/float.blood
/// `x` as an owned `str` with exactly `decimals` digits after the point (no point and no digits
/// when 0), rounding its exact binary64 value with ties to even: `fmt_f64_fixed_ties_even(12.25, 1)`
/// is `12.2`, `fmt_f64_fixed_ties_even(12.75, 1)` is `12.8`, `-0.0` (and `-0.5` at `0` decimals)
/// keeps its sign, and NaN and the infinities print `NaN`, `inf` and `-inf`. `decimals` above 18
/// is clamped to 18.
pub fn fmt_f64_fixed_ties_even(x: f64, decimals: u64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_f64_ties_even(&mut out, x, rt::fixed_decimals(decimals));
    out
}

// std/text/float.blood
/// `x` as an owned `str` in scientific notation `d.ddde±dd` (no decimal point when 0; lowercase
/// `e`, explicit `+` or `-` exponent sign, and at least two zero-padded exponent digits),
/// rounding its exact value half away from zero: `fmt_f64_sci(2.0 / 3.0, 2)` is `6.67e-01`,
/// `-0.0` keeps its sign (`-0.00e+00`), and NaN and infinities print `NaN`, `inf` and `-inf`.
/// `decimals` above 18 is clamped to 18.
pub fn fmt_f64_sci(x: f64, decimals: u64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_f64_sci(&mut out, x, rt::fixed_decimals(decimals));
    out
}

// std/text/ops.blood
/// `x` in lowercase hexadecimal, zero-filled to at least `width` digits, as an owned `str`:
/// `fmt_hex_u64(31, 4)` is `"001f"`.
pub fn fmt_hex_u64(x: u64, width: u64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_hex_u64(&mut out, x, width);
    out
}

// std/text/ops.blood
/// `x` in uppercase hexadecimal, zero-filled to at least `width` digits, as an owned `str`:
/// `fmt_hex_u64_upper(31, 4)` is `"001F"`.
pub fn fmt_hex_u64_upper(x: u64, width: u64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_hex_u64_upper(&mut out, x, width);
    out
}

// std/text/fmt.blood
/// `x` wrapped in double quotes and escaped as [[std.text.push_quoted]] writes it, as an owned `str`.
pub fn fmt_quoted(x: &str) -> Str {
    let n: u64 = x.len() as u64;
    if n <= 21 {
        let bs = x.as_bytes();
        let first: u64 = rt::find_quote_escape_small(bs, n);
        if first == n {
            if n == 0 {
                return Str::lit("\"\"");
            }
            let mut tmp: [u8; 24] = [34u8; 24];
            rt::copy_bytes_range(&mut tmp, 1, bs, 0, n);
            return Str::from(rt::raw_str_view(&tmp[..n.wrapping_add(2) as usize]));
        }
        let mut tmp: [u8; 96] = [0u8; 96];
        return Str::from(rt::raw_str_view({
            let end_1__ = rt::quote_small_escaped(bs, n, first, &mut tmp) as usize;
            &tmp[..end_1__]
        }));
    }
    if n <= 62 {
        let bs = x.as_bytes();
        if rt::find_quote_escape(bs, 0, n) == n {
            let mut tmp: [u8; 64] = [34u8; 64];
            let mut i: u64 = 0;
            while i.wrapping_add(16) <= n {
                U8x16::load(bs, i as usize).store(&mut tmp, i.wrapping_add(1) as usize);
                i = i.wrapping_add(16);
            }
            if i < n {
                rt::copy_bytes_range(&mut tmp, i.wrapping_add(1), bs, i, n.wrapping_sub(i));
            }
            return Str::from(rt::raw_str_view(&tmp[..n.wrapping_add(2) as usize]));
        }
    }
    // Pre-size via `Bytes` rather than `std.text.with_capacity` (whose runtime path reads TLS and
    // raw memory) so `fmt_quoted` stays deterministic, `const`/VM-evaluable, and single-allocation
    // on both native and VM lanes.
    // Pre-size via `Bytes` rather than `std.text.with_capacity` (whose runtime path reads TLS and
    // raw memory) so `fmt_quoted` stays deterministic, `const`/VM-evaluable, and single-allocation
    // on both native and VM lanes.
    let mut out: Bytes = Bytes::with_capacity(n.wrapping_add(2) as usize);
    rt::write_quoted::<Bytes>(&mut out, x);
    let len: u64 = out.len() as u64;
    rt::text_into_str(out, len)
}

// std/unicode.blood
/// `c` under simple case folding (CaseFolding.txt statuses C and S): a one-scalar mapping, so
/// `ß` stays `ß`. Scalars without a folding are themselves.
#[inline]
pub fn fold_char(c: u32) -> u32 {
    if c >= 65 && c <= 90 {
        rt::text::Char(c + 32)
    } else if c < 128 {
        c
    } else {
        rt::text::Char(rt::case_map(c, 2))
    }
}

// std/text/bytes.blood
/// `bs` as text, or `Malformed { at }` at the first byte that is not valid UTF-8. The result
/// owns its bytes, so later writes to `bs` leave it unchanged.
pub fn from_utf8(bs: &Vec<u8>) -> Result<Str, Malformed> {
    bytes_to_str(bs)
}

// std/text.blood
/// Decodes raw bytes as UTF-8, replacing each maximal ill-formed subsequence (Unicode Standard
/// §3.9 Table 3-7) with `U+FFFD`. Valid UTF-8 takes the SIMD validation fast path and copies
/// directly into an owned `str`; invalid inputs bulk-copy the validated prefix and step the
/// remainder through `std.bytes.utf8_step`.
/// Callers that already own a [[std.bytes.Bytes]] buffer can use
/// [[std.bytes.Bytes.into_str_lossy]] to transfer its backing storage without copying when valid.
pub fn from_utf8_lossy(bytes: &[u8]) -> Str {
    if bytes.is_empty() {
        return Str::new();
    }
    match bytes_to_str(bytes) {
        Ok(v) => v,
        Err(Malformed { at }) => rt::from_utf8_lossy_from(bytes, at),
    }
}

// std/text.blood
/// Decodes raw bytes as Windows-1252 (WHATWG Encoding Standard) into a fresh owned `str`.
///
/// Bytes `0x00..=0x7F` and `0xA0..=0xFF` map to `U+0000..=U+007F` and `U+00A0..=U+00FF`. Bytes
/// `0x80..=0x9F` use the WHATWG Windows-1252 mapping, where the five unassigned C1 bytes (`0x81`,
/// `0x8D`, `0x8F`, `0x90`, `0x9D`) map to the C1 control scalars `U+0081`, `U+008D`, `U+008F`,
/// `U+0090`, and `U+009D` (infallible, matching browsers and `encoding_rs`). Callers requiring
/// strict rejection of those five bytes should inspect the input before calling.
///
/// Pure and `const`-evaluable. Empty input returns `""`; pure-ASCII input takes the
/// [[std.bytes.find_non_ascii]] fast path and copies once; outputs up to 23 UTF-8 bytes stay
/// inline with no heap allocation; longer outputs allocate one exact-sized buffer.
pub fn from_windows_1252(bytes: &[u8]) -> Str {
    let n: u64 = bytes.len() as u64;
    if n == 0 {
        return Str::new();
    }
    let first: u64 = rt::ascii_prefix_end(bytes, 0);
    if first == n {
        return Str::from(rt::raw_str_view(bytes));
    }
    let total: u64 = n + rt::win1252_utf8_extra(bytes, first);
    if total <= 23 {
        let mut tmp: [u8; 24] = [0u8; 24];
        let written: u64 = rt::win1252_decode_into(&mut tmp[..total as usize], bytes, first);
        return Str::from(rt::raw_str_view(&tmp[..written as usize]));
    }
    let mut out: Vec<u8> = Vec::new();
    rt::grow_u8(&mut out, 0, total);
    let dst = &mut out[..total as usize];
    let written: u64 = rt::win1252_decode_into(dst, bytes, first);
    rt::text_into_str(out, written)
}

// std/text/utf8.blood
/// Borrows the half-open byte range `from..to` of `s` as a zero-copy `view str`, or `.None` when
/// `from > to`, `to > s.len()`, or either edge falls inside a UTF-8 scalar. The trapping
/// counterpart is `s[from..to]`.
#[inline]
pub fn get_view(s: &str, from: u64, to: u64) -> Option<&str> {
    if from <= to
        && to <= s.len() as u64
        && rt::text::is_char_boundary(s, from)
        && rt::text::is_char_boundary(s, to)
    {
        Some(&s[from as usize..to as usize])
    } else {
        None
    }
}

// std/unicode.blood
/// How many extended grapheme clusters `s` holds. Linear in its length.
pub fn grapheme_count(s: &str) -> u64 {
    let d = s.as_bytes();
    let n: u64 = d.len() as u64;
    if n <= 1 {
        return n;
    }
    if d.len() as u64 != n {
        return 0;
    }
    if n < 32 {
        if n >= 16 {
            let v0: U8x16 = U8x16::load(d, 0);
            let v1: U8x16 = U8x16::load(d, n.wrapping_sub(16) as usize);
            let v13: U8x16 = U8x16::splat(13);
            if !((v0 | v1).ge(U8x16::splat(128u8)) | v0.eq(v13) | v1.eq(v13)).any() {
                return n;
            }
        } else if n >= 8 {
            if rt::is_ascii_no_cr_u64(load_u64_le(d, 0))
                && rt::is_ascii_no_cr_u64(load_u64_le(d, n.wrapping_sub(8)))
            {
                return n;
            }
        } else if n >= 4 {
            if rt::is_ascii_no_cr_u32(load_u32_le(d, 0))
                && rt::is_ascii_no_cr_u32(load_u32_le(d, n.wrapping_sub(4)))
            {
                return n;
            }
        } else if (d[0] | d[1] | d[n.wrapping_sub(1) as usize]) < 128 && d[0] != 13 && d[1] != 13 {
            return n;
        }
        return rt::grapheme_count_slow(s, 0);
    }
    let v13: U8x32 = U8x32::splat(13);
    let mut i: u64 = 0;
    if n >= 128 {
        let lim128: u64 = n.wrapping_sub(128);
        while i <= lim128 {
            let w4_: &[_; 128] = rt::window(d, i);
            let v0: U8x32 = U8x32::load(w4_, 0);
            let v1: U8x32 = U8x32::load(w4_, 32);
            let v2: U8x32 = U8x32::load(w4_, 64);
            let v3: U8x32 = U8x32::load(w4_, 96);
            let cr: M8x32 = (v0.eq(v13) | v1.eq(v13)) | (v2.eq(v13) | v3.eq(v13));
            if (((v0 | v1) | (v2 | v3)).ge(U8x32::splat(128u8)) | cr).any() {
                break;
            }
            i = i.wrapping_add(128);
        }
    }
    let lim32: u64 = n.wrapping_sub(32);
    while i <= lim32 {
        let v: U8x32 = U8x32::load(d, i as usize);
        if (v.ge(U8x32::splat(128u8)) | v.eq(v13)).any() {
            break;
        }
        i = i.wrapping_add(32);
    }
    if i == n {
        return n;
    }
    if i > lim32 {
        let vt: U8x32 = U8x32::load(d, lim32 as usize);
        if !(vt.ge(U8x32::splat(128u8)) | vt.eq(v13)).any() {
            return n;
        }
    }
    if i > 0
        && d[i as usize] >= 128
        && d[i.wrapping_sub(1) as usize] >= 32
        && d[i.wrapping_sub(1) as usize] < 127
    {
        i = i.wrapping_sub(1);
    }
    rt::grapheme_count_slow(s, i)
}

// std/unicode.blood
/// The terminal cells the one grapheme cluster `g` takes: its first scalar's `char_width`,
/// widened to 2 by a VS16 (U+FE0F), an emoji skin-tone modifier, an emoji ZWJ sequence, a wide
/// scalar after a Prepend, or a flag pair. Pass a slice `s[at..next_grapheme(s, at)]`.
#[inline]
pub fn grapheme_width(g: &str) -> u64 {
    if g.is_empty() {
        return 0;
    }
    if g.len() == 1 {
        let b: u8 = g.as_bytes()[0];
        if b < 128 {
            return if b >= 32 && b < 127 { 1 } else { 0 };
        }
    }
    rt::text::cluster_at(g, 0).width
}

// std/text/fmt.blood
/// The bytes `write_i64` writes: the magnitude's digits, one more for the sign.
#[inline]
pub fn i64_len(x: i64) -> u64 {
    rt::text::decimal_len(rt::i64_::unsigned_abs(x)) + (if x < 0 { 1 } else { 0 })
}

// std/unicode.blood
/// Whether `c` has the Unicode `Alphabetic` derived property (`DerivedCoreProperties.txt`:
/// `Lu | Ll | Lt | Lm | Lo | Nl | Other_Alphabetic`, matching [[std.text.unicode_version]]).
#[inline]
pub fn is_alphabetic(c: u32) -> bool {
    rt::is_alphabetic_u32(c)
}

// std/unicode.blood
/// Whether `c` has the Unicode `Alphabetic` property or General Category `Number`
/// (`Nd | Nl | No` from `DerivedGeneralCategory.txt`, matching [[std.text.unicode_version]]).
#[inline]
pub fn is_alphanumeric(c: u32) -> bool {
    rt::is_alphanumeric_u32(c)
}

// std/text/utf8.blood
/// Whether every byte of `s` is ASCII (under 128), without allocating or copying.
/// Delegates to [[std.bytes.is_ascii]].
#[inline]
pub fn is_ascii(s: &str) -> bool {
    rt::bytes::is_ascii(s.as_bytes())
}

// std/text/case.blood
#[inline]
pub const fn is_ascii_alnum(b: u8) -> bool {
    b.is_ascii_alphabetic() || b.is_ascii_digit()
}

// std/text/case.blood
/// ASCII hexadecimal digit (`'0'..'9'`, `'a'..'f'`, or `'A'..'F'`).
#[inline]
pub fn is_ascii_hexdigit(b: u8) -> bool {
    b.is_ascii_digit() || (b >= b'a' && b <= b'f') || (b >= b'A' && b <= b'F')
}

// std/text/case.blood
#[inline]
pub const fn is_ascii_lower(b: u8) -> bool {
    b >= 97 && b <= 122
}

// std/text/case.blood
/// Space, tab, line feed, form feed or carriage return, as Rust's `u8.is_ascii_whitespace`.
#[inline]
pub fn is_ascii_space(b: u8) -> bool {
    b == 32 || b == 9 || b == 10 || b == 12 || b == 13
}

// std/text/case.blood
#[inline]
pub const fn is_ascii_upper(b: u8) -> bool {
    b >= 65 && b <= 90
}

// std/text/utf8.blood
/// Whether byte `at` starts a scalar (or is the end of `s`).
#[inline]
pub fn is_char_boundary(s: &str, at: u64) -> bool {
    at == s.len() as u64 || at < s.len() as u64 && (s.as_bytes()[at as usize] & 192) != 128
}

// std/text/ops.blood
/// Whether `s` has no bytes.
pub fn is_empty(s: &str) -> bool {
    s.is_empty()
}

// std/unicode.blood
/// Whether `c` has the Unicode White_Space property.
#[inline]
pub fn is_whitespace(c: u32) -> bool {
    if c <= 32 {
        c == 32 || (c >= 9 && c <= 13)
    } else if c < 133 || c > 12288 {
        false
    } else {
        c == 133
            || c == 160
            || c == 5760
            || (c >= 8192 && c <= 8202)
            || (c >= 8232 && c <= 8233)
            || c == 8239
            || c == 8287
            || c == 12288
    }
}

// std/text/split.blood
/// `parts` with `sep` between each two: `join(split(s, sep), sep)` is `s`. `0` parts return
/// `""`; `1` part returns a clone directly. An attempted single-pass 64-byte stack scratch fast
/// path handles `sep.len == 1 && n <= 64` when `parts[0].len <= 56`, and `else if sep.len <= 8
/// && n <= 64` when `parts[0].len <= 64`, returning inline SSO with zero heap allocations for
/// `<= 23` bytes or one heap `buf<u8>` adopted directly as the `str` by `join_fast_finish`
/// whenever the result fits within 64 bytes. Joins that skip or overflow either fast path
/// delegate to [[join_slow]], which computes the exact checked length once, returns `""` when
/// `total == 0`, assembles on a 24-byte stack array (SSO) when `total <= 23`, or fills one
/// `buf<u8>` when `total > 23` using 8-byte word stores for eligible short writes while
/// `pos <= total - 8` and `copy_bytes_range` for wider or tail writes.
pub fn join(parts: &Vec<Str>, sep: &str) -> Str {
    let n: u64 = parts.len() as u64;
    if n == 0 {
        return Str::new();
    }
    if n == 1 {
        return parts[0].clone();
    }
    let items = parts;
    let sep_bytes = sep.as_bytes();
    let sep_len: u64 = sep_bytes.len() as u64;
    if sep_len == 1 && n <= 64 {
        let head = items[0].as_bytes();
        let mut pos: u64 = head.len() as u64;
        if pos <= 56 {
            let mut tmp: [u8; 64] = [0u8; 64];
            let b0: u8 = sep_bytes[0];
            let b0w: u64 = b0 as u64;
            rt::copy_bytes_range(&mut tmp, 0, head, 0, pos);
            let fit: bool = 'find_1: {
                for i in 1u64..n {
                    let part = items[i as usize].as_bytes();
                    let plen: u64 = part.len() as u64;
                    let tail: u64 = plen.wrapping_sub(4);
                    if pos <= 56 && tail < 4 {
                        let lo: u64 = load_u32_le(part, 0) as u64;
                        let hi: u64 = load_u32_le(part, tail) as u64;
                        store_u64_le(
                            &mut tmp,
                            pos,
                            b0w | (lo << 8u64)
                                | hi.wrapping_shl((tail.wrapping_add(1) << 3u64) as u32),
                        );
                        pos = pos.wrapping_add(1).wrapping_add(plen);
                    } else if pos < 64 && plen < 64u64.wrapping_sub(pos) {
                        tmp[pos as usize] = b0;
                        rt::copy_bytes_range(&mut tmp, pos.wrapping_add(1), part, 0, plen);
                        pos = pos.wrapping_add(1).wrapping_add(plen);
                    } else {
                        break 'find_1 false;
                    }
                }
                true
            };
            if fit {
                return rt::join_fast_finish(tmp, pos);
            }
        }
    } else if sep_len <= 8 && n <= 64 {
        let head = items[0].as_bytes();
        let hlen: u64 = head.len() as u64;
        if hlen <= 64 {
            let mut tmp: [u8; 64] = [0u8; 64];
            let sep_w: u64 = rt::join_word_le(sep_bytes, sep_len);
            let mut pos: u64 = hlen;
            if hlen <= 8 {
                store_u64_le(&mut tmp, 0, rt::join_word_le(head, hlen));
            } else {
                rt::copy_bytes_range(&mut tmp, 0, head, 0, hlen);
            }
            let sep_shift: u64 = sep_len << 3u64;
            let fit: bool = if sep_len < 8 {
                let max_part: u64 = 8u64.wrapping_sub(sep_len);
                'find_3: {
                    for i in 1u64..n {
                        let part = items[i as usize].as_bytes();
                        let plen: u64 = part.len() as u64;
                        let tail: u64 = plen.wrapping_sub(4);
                        if plen <= max_part && pos <= 56 {
                            if tail < 4 {
                                let lo: u64 = load_u32_le(part, 0) as u64;
                                let hi: u64 = load_u32_le(part, tail) as u64;
                                let part_w: u64 = lo | hi.wrapping_shl((tail << 3u64) as u32);
                                store_u64_le(
                                    &mut tmp,
                                    pos,
                                    sep_w | part_w.wrapping_shl(sep_shift as u32),
                                );
                            } else {
                                store_u64_le(
                                    &mut tmp,
                                    pos,
                                    sep_w
                                        | rt::join_word_le(part, plen)
                                            .wrapping_shl(sep_shift as u32),
                                );
                            }
                            pos = pos.wrapping_add(sep_len).wrapping_add(plen);
                        } else if pos <= 64
                            && sep_len <= 64u64.wrapping_sub(pos)
                            && plen <= 64u64.wrapping_sub(pos).wrapping_sub(sep_len)
                        {
                            let need: u64 = sep_len.wrapping_add(plen);
                            if sep_len > 0 {
                                if pos <= 56 {
                                    store_u64_le(&mut tmp, pos, sep_w);
                                } else {
                                    rt::copy_bytes_range(&mut tmp, pos, sep_bytes, 0, sep_len);
                                }
                            }
                            let at: u64 = pos.wrapping_add(sep_len);
                            if at <= 56 && plen <= 8 {
                                store_u64_le(&mut tmp, at, rt::join_word_le(part, plen));
                            } else if plen > 0 {
                                rt::copy_bytes_range(&mut tmp, at, part, 0, plen);
                            }
                            pos = pos.wrapping_add(need);
                        } else {
                            break 'find_3 false;
                        }
                    }
                    true
                }
            } else {
                'find_5: {
                    for i in 1u64..n {
                        let part = items[i as usize].as_bytes();
                        let plen: u64 = part.len() as u64;
                        if pos <= 56 && plen <= 56u64.wrapping_sub(pos) {
                            let need: u64 = sep_len.wrapping_add(plen);
                            store_u64_le(&mut tmp, pos, sep_w);
                            let at: u64 = pos.wrapping_add(sep_len);
                            if at <= 56 && plen <= 8 {
                                store_u64_le(&mut tmp, at, rt::join_word_le(part, plen));
                            } else if plen > 0 {
                                rt::copy_bytes_range(&mut tmp, at, part, 0, plen);
                            }
                            pos = pos.wrapping_add(need);
                        } else {
                            break 'find_5 false;
                        }
                    }
                    true
                }
            };
            if fit {
                return rt::join_fast_finish(tmp, pos);
            }
        }
    }
    rt::join_slow(items, sep_bytes)
}

// std/text/ops.blood
/// The lines of `s` as `std.bytes.next_line` reads them: split at each `\n`, with one `\r` before
/// a line's end dropped, and no empty line after a final `\n` (`lines("a\r\nb\r")` is
/// `["a", "b"]`, `lines("")` is `[]`).
pub fn lines(s: &str) -> Vec<Str> {
    let n: u64 = s.len() as u64;
    if n == 0 {
        return Vec::new();
    }
    let hay = s.as_bytes();
    let raw_first: u64 = rt::bytes::find_byte(hay, 0, n, 10);
    let first_nl: u64 = if raw_first >= n { n } else { raw_first };
    let first_end: u64 = if first_nl > 0 && s.as_bytes()[first_nl.wrapping_sub(1) as usize] == b'\r'
    {
        first_nl.wrapping_sub(1)
    } else {
        first_nl
    };
    if first_nl == n || first_nl.wrapping_add(1) == n {
        let mut out: Vec<Str> = Vec::with_capacity(1);
        out.push(Str::from(&s[..first_end as usize]));
        return out;
    }
    let mut start: u64 = first_nl.wrapping_add(1);
    let cap: u64 = if n.wrapping_sub(start) >= 256 {
        rt::bytes::count_byte(&hay[start as usize..n as usize], 10).wrapping_add(2)
    } else if n >= 32 {
        8
    } else {
        4
    };
    let mut out: Vec<Str> = Vec::with_capacity(cap as usize);
    out.push(Str::from(&s[..first_end as usize]));
    let mut i: u64 = start;
    if hay.len() as u64 == n && n >= 64 {
        let lim: u64 = n.wrapping_sub(64);
        let vnl: U8x32 = U8x32::splat(10);
        while i <= lim {
            let w5_: &[_; 64] = rt::window(hay, i);
            let mut m: u64 = U8x32::load(w5_, 0).eq(vnl).bitmask() as u64
                | ((U8x32::load(w5_, 32).eq(vnl).bitmask() as u64) << 32u64);
            while m != 0 {
                let hit: u64 = i.wrapping_add(m.trailing_zeros() as u64);
                if hit > start {
                    let end: u64 = if hay[hit.wrapping_sub(1) as usize] == 13 {
                        hit.wrapping_sub(1)
                    } else {
                        hit
                    };
                    out.push(Str::from(&s[start as usize..end as usize]));
                } else {
                    out.push(Str::new());
                }
                start = hit.wrapping_add(1);
                m = m & m.wrapping_sub(1);
            }
            i = i.wrapping_add(64);
        }
    }
    while start < n {
        let nl: u64 = rt::bytes::find_byte(hay, i, n, 10);
        if nl >= n {
            let end: u64 = if hay[n.wrapping_sub(1) as usize] == 13 {
                n.wrapping_sub(1)
            } else {
                n
            };
            out.push(Str::from(&s[start as usize..end as usize]));
            break;
        }
        if nl > start {
            let end: u64 = if hay[nl.wrapping_sub(1) as usize] == 13 {
                nl.wrapping_sub(1)
            } else {
                nl
            };
            out.push(Str::from(&s[start as usize..end as usize]));
        } else {
            out.push(Str::new());
        }
        start = nl.wrapping_add(1);
        i = start;
    }
    out
}

// std/text/split.blood
/// The lines of `s` as [[std.text.lines]] reads them — split at each `\n`, one `\r`
/// before a line's end dropped, no empty line after a final `\n` — as zero-copy
/// `view str` slices. The vector's spine grows with the lines; no line copies a byte.
pub fn lines_views(s: &str) -> Vec<&str> {
    let n: u64 = s.len() as u64;
    if n == 0 {
        return Vec::new();
    }
    let sb = s.as_bytes();
    let cap: u64 = if n >= 256 {
        rt::bytes::count_byte(sb, 10).wrapping_add(1)
    } else {
        0
    };
    let mut out = Vec::with_capacity(cap as usize);
    let mut start: u64 = 0;
    let mut i: u64 = 0;
    if sb.len() as u64 == n && n >= 64 {
        let lim: u64 = n.wrapping_sub(64);
        while i <= lim {
            let w6_: &[_; 64] = rt::window(sb, i);
            let v0: U8x32 = U8x32::load(w6_, 0);
            let v1: U8x32 = U8x32::load(w6_, 32);
            let mut m: u64 = v0.eq(U8x32::splat(10u8)).bitmask() as u64
                | ((v1.eq(U8x32::splat(10u8)).bitmask() as u64) << 32u64);
            while m != 0 {
                let nl: u64 = i.wrapping_add(m.trailing_zeros() as u64);
                let end: u64 = if nl > start && sb[nl.wrapping_sub(1) as usize] == 13 {
                    nl.wrapping_sub(1)
                } else {
                    nl
                };
                let seg = &s[start as usize..end as usize];
                out.push(seg);
                start = nl.wrapping_add(1);
                m = m & m.wrapping_sub(1);
            }
            i = i.wrapping_add(64);
        }
    }
    // Resume from `i` (not `start`) so a line spanning past the last 64-byte block is never rescanned.
    // Resume from `i` (not `start`) so a line spanning past the last 64-byte block is never rescanned.
    while i < n {
        let nl: u64 = rt::bytes::find_byte(sb, i, n, 10);
        if nl >= n {
            break;
        }
        let end: u64 = if nl > start && sb[nl.wrapping_sub(1) as usize] == 13 {
            nl.wrapping_sub(1)
        } else {
            nl
        };
        let seg = &s[start as usize..end as usize];
        out.push(seg);
        start = nl.wrapping_add(1);
        i = nl.wrapping_add(1);
    }
    if start < n {
        let end: u64 = if sb[n.wrapping_sub(1) as usize] == 13 {
            n.wrapping_sub(1)
        } else {
            n
        };
        let seg = &s[start as usize..end as usize];
        out.push(seg);
    }
    out
}

// std/text/case.blood
/// `s` with every scalar in its simple lowercase form ([[std.text.lower_char]]): `"ÄBC"` is
/// `"äbc"` and `"Σ"` is `"σ"`. The mapping is one scalar to one, from UnicodeData.txt, so the
/// byte length can change (`İ` is two bytes, `i` is one) and Unicode's full mapping is not
/// applied: `İ` lowercases to `i`, where full casing would give `i` plus a combining dot.
#[inline]
pub fn lower(s: &str) -> Str {
    rt::map_case(s, false)
}

// std/unicode.blood
/// `c`'s simple lowercase mapping (UnicodeData.txt), or `c` when it has none.
#[inline]
pub fn lower_char(c: u32) -> u32 {
    if c >= 65 && c <= 90 {
        rt::text::Char(c + 32)
    } else if c < 128 {
        c
    } else {
        rt::text::Char(rt::case_map(c, 0))
    }
}

// std/text.blood
/// Whether `needle` occurs in `s` at byte `at`; false when it would run past the end.
///
/// The scans here are counted `for` loops, which the checker proves end, so a refined type's
/// law, a guard or a `const` may call them: `type Abs = str where self.starts_with("/")`.
#[inline(always)]
pub fn matches_at(s: &str, at: u64, needle: &str) -> bool {
    let m: u64 = needle.len() as u64;
    let n: u64 = s.len() as u64;
    if at > n || m > n.wrapping_sub(at) {
        return false;
    }
    if m == 0 {
        return true;
    }
    let sb = s.as_bytes();
    let sub = &sb[at as usize..at.wrapping_add(m) as usize];
    let nb = needle.as_bytes();
    if m < 4 {
        let mid: u64 = m >> 1u64;
        let last: u64 = m.wrapping_sub(1);
        ((sub[0] ^ nb[0])
            | (sub[mid as usize] ^ nb[mid as usize])
            | (sub[last as usize] ^ nb[last as usize]))
            == 0
    } else if m < 8 {
        let tail: u64 = m.wrapping_sub(4);
        ((load_u32_le(sub, 0) ^ load_u32_le(nb, 0))
            | (load_u32_le(sub, tail) ^ load_u32_le(nb, tail)))
            == 0
    } else if m <= 16 {
        let tail: u64 = m.wrapping_sub(8);
        ((load_u64_le(sub, 0) ^ load_u64_le(nb, 0))
            | (load_u64_le(sub, tail) ^ load_u64_le(nb, tail)))
            == 0
    } else {
        rt::matches_wide(sub, nb)
    }
}

// std/text/split.blood
/// The piece of `s` from byte `at` up to the next `sep` (or the end), moving `at` past that `sep`.
/// Fails once every piece is out, so `"a,b"` gives `"a"`, `"b"`, then fails, and `"a,"` gives
/// `"a"`, `""`. An owned copy: a plain `-> str` result owns its bytes.
/// Start with `at` at 0:
///
/// ```text
/// let at: u64 = 0;
/// let first: str = std.text.next_field(line, ",", mut at)?;
/// ```
pub fn next_field(s: &str, sep: &str, at: &mut u64) -> Result<Str, NotFound> {
    assert!(!sep.is_empty());
    if *at > s.len() as u64 {
        Err(NotFound {})
    } else {
        let start: u64 = *at;
        let end: u64 =
            rt::text::find_sub_in(s, start, s.len() as u64, sep).unwrap_or(s.len() as u64);
        *at = if end == s.len() as u64 {
            s.len() as u64 + 1
        } else {
            end + sep.len() as u64
        };
        Ok(Str::from(&s[start as usize..end as usize]))
    }
}

// std/unicode.blood
#[inline]
pub fn next_grapheme(s: &str, at: u64) -> u64 {
    assert!(at < s.len() as u64 && rt::text::is_char_boundary(s, at));
    let b = s.as_bytes();
    rt::text::next_grapheme_bytes(b, at)
}

// std/unicode.blood
/// The end of the extended grapheme cluster (UAX #29) starting at byte `at` in arbitrary `bytes`,
/// returning `bytes.len` when `at >= bytes.len`. Valid UTF-8 (including validly encoded `U+FFFD`)
/// matches [[std.text.next_grapheme]] with zero heap allocation. Every malformed byte (stray
/// continuation `0x80..0xBF`, invalid lead `0xC0..0xC1` or `0xF5..0xFF`, overlong encoding,
/// UTF-16 surrogate, code point past `U+10FFFF`, or truncated sequence) forms its own standalone
/// 1-byte cluster: it returns `at + 1` and never joins a preceding or following scalar or byte.
pub fn next_grapheme_bytes(bytes: &[u8], at: u64) -> u64 {
    let n: u64 = bytes.len() as u64;
    if at >= n {
        return n;
    }
    let b0: u8 = bytes[at as usize];
    if b0 < 128 {
        if b0 != 13 {
            if at.wrapping_add(1) >= n
                || bytes[at.wrapping_add(1) as usize] < 128
                || b0 < 32
                || b0 == 127
            {
                return at.wrapping_add(1);
            }
        } else {
            return if at.wrapping_add(1) < n && bytes[at.wrapping_add(1) as usize] == 10 {
                at.wrapping_add(2)
            } else {
                at.wrapping_add(1)
            };
        }
    }
    rt::next_grapheme_bytes_slow(bytes, at, n)
}

// std/text/split.blood
/// The bounds `(start, end)` of the first word of `s` at or after byte `at`: a run of bytes
/// that are not ASCII whitespace. `start == s.len` when no word is left.
pub fn next_word(s: &str, at: u64) -> (u64, u64) {
    let start: u64 = rt::text::skip_bytes(s, at, rt::text::is_ascii_space);
    if start >= s.len() as u64 {
        (s.len() as u64, s.len() as u64)
    } else {
        (
            start,
            rt::text::find_byte_from(s, start, rt::text::is_ascii_space).unwrap_or(s.len() as u64),
        )
    }
}

// std/text.blood
/// `s` as a whole-string decimal `i64`, with an optional leading `+` or `-`: the signed
/// counterpart of [[std.text.parse_u64]], strict about the whole string the same way. Fails
/// `Malformed { at }` at the first byte outside the number and `Overflow` past the `i64` range.
pub fn parse_i64(s: &str) -> Result<i64, rt::OneOf2<Malformed, Overflow>> {
    rt::num::parse_i64(s)
}

// std/text.blood
/// `s` as a whole-string decimal `u64`, with an optional leading `+`: every byte must be part
/// of the number, so `"80x"`, `""`, `" 80"` and `"-1"` fail rather than parse a prefix.
/// [[std.bytes.parse_u64]] is the cursor form that stops at the first non-digit and leaves the
/// rest for its caller. Fails `Malformed { at }` at the first byte outside the number (`s.len`
/// when it is empty) and `Overflow` past `u64.MAX`.
pub fn parse_u64(s: &str) -> Result<u64, rt::OneOf2<Malformed, Overflow>> {
    rt::num::parse_u64(s)
}

// std/unicode.blood
/// The start of the extended grapheme cluster that ends at byte `at` (UAX #29), the inverse of
/// `next_grapheme`. `at` must be a boundary after the start.
#[inline]
pub fn prev_grapheme(s: &str, at: u64) -> u64 {
    assert!(at > 0 && rt::text::is_char_boundary(s, at));
    let b = s.as_bytes();
    rt::text::prev_grapheme_bytes(b, at)
}

// std/unicode.blood
/// The start of the extended grapheme cluster (UAX #29) ending at byte `at` in arbitrary `bytes`,
/// the inverse of [[std.text.next_grapheme_bytes]]. Clamps `at` to `bytes.len`, returns `0` when
/// the clamped offset is `0`, never reads at or past `at`, and treats every malformed byte
/// (including a valid multi-byte scalar truncated by `at`) as a standalone 1-byte cluster using
/// bounded O(1) lookback per step.
pub fn prev_grapheme_bytes(bytes: &[u8], at: u64) -> u64 {
    let end: u64 = if at > bytes.len() as u64 {
        bytes.len() as u64
    } else {
        at
    };
    if end == 0 {
        return 0;
    }
    let b: u8 = bytes[end.wrapping_sub(1) as usize];
    if b < 128 {
        if b == 10 {
            return if end >= 2 && bytes[end.wrapping_sub(2) as usize] == 13 {
                end.wrapping_sub(2)
            } else {
                end.wrapping_sub(1)
            };
        }
        if end == 1 || bytes[end.wrapping_sub(2) as usize] < 128 || b < 32 || b == 127 {
            return end.wrapping_sub(1);
        }
    }
    rt::prev_grapheme_bytes_slow(bytes, end)
}

// std/text.blood
pub fn push_ascii(s: &mut Str, c: u8) {
    rt::text::push_byte(s, c);
}

// std/text.blood
/// Appends `"true"` or `"false"`, matching `std.Show` for `bool`, with no allocation.
#[inline]
pub fn push_bool(s: &mut Str, x: bool) {
    s.push_str(if x { "true" } else { "false" });
}

// std/text.blood
/// Appends the one ASCII byte `b` with no heap block, Arena frame, or temporary drop: slices a
/// 1-byte `view str` from the static 128-byte ASCII literal and passes it to [[std.text.push]], so
/// LLVM folds every bounds and UTF-8 boundary check away while the BIR VM runs the same pure code.
/// A byte at or past 128 is one byte of a multi-byte scalar and no prefix of one is a string, so
/// the check refuses it on both hosts; append a Unicode scalar with [[std.text.push_char]] instead.
#[inline]
pub fn push_byte(s: &mut Str, b: u8) {
    assert!(b < 128);
    let table = "\u{0}\u{1}\u{2}\u{3}\u{4}\u{5}\u{6}\u{7}\u{8}\t\n\u{b}\u{c}\r\u{e}\u{f}\u{10}\u{11}\u{12}\u{13}\u{14}\u{15}\u{16}\u{17}\u{18}\u{19}\u{1a}\u{1b}\u{1c}\u{1d}\u{1e}\u{1f} !\"#\u{24}%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\u{7f}";
    let i: u64 = b as u64;
    let ch = &table[i as usize..(i + 1) as usize];
    s.push_str(ch);
}

// std/text.blood
pub fn push_char(s: &mut Str, c: u32) {
    if c < 128 {
        rt::text::push_byte(s, c as u8);
    } else {
        s.push_str(&rt::text::from_scalar(c));
    }
}

// std/text/float.blood
/// Appends `x` at `f32` width with exactly `decimals` digits after the point. Every `f32` is an
/// exact `f64`, so this is [[std.text.push_f64]] on the widened value: the same rounding, sign,
/// `-0.0`, NaN and infinity forms, bit for bit.
pub fn push_f32(s: &mut Str, x: f32, decimals: u8) {
    assert!(decimals <= 18);
    rt::text::push_f64(s, x as f64, decimals);
}

// std/text/float.blood
/// Appends `x` at `f32` width in scientific notation `d.ddde±dd`. Every `f32` is an exact `f64`,
/// so this is [[std.text.push_f64_sci]] on the widened value: the same rounding, sign, `-0.0`,
/// NaN and infinity forms, bit for bit.
pub fn push_f32_sci(s: &mut Str, x: f32, decimals: u8) {
    assert!(decimals <= 18);
    rt::text::push_f64_sci(s, x as f64, decimals);
}

// std/text/float.blood
/// Appends the shortest decimal that reads back as exactly `x` as an `f32` (one correct
/// rounding), and of those the nearest, laid out as [[std.text.push_f64_shortest]] lays out an
/// `f64`: `0.1`, not the `0.10000000149011612` its `f64` widening shows. The digits are
/// [[zmij32_decimal]]'s, so no candidate is ever formatted and parsed back.
pub fn push_f32_shortest(s: &mut Str, x: f32) {
    let bits: u64 = x.to_bits() as u64;
    let neg: bool = (bits >> 31u64) != 0;
    let ieee_exp: u64 = (bits >> 23u64) & 0xff;
    let ieee_mant: u64 = bits & 0x7f_ffff;
    if ieee_exp == 0xff {
        if ieee_mant != 0 {
            s.push_str("NaN");
        } else if neg {
            s.push_str("-inf");
        } else {
            s.push_str("inf");
        }
        return;
    }
    if ieee_exp == 0 && ieee_mant == 0 {
        if neg {
            s.push_str("-0.0");
        } else {
            s.push_str("0.0");
        }
        return;
    }
    let (d0, d1, klen, e): (u64, u64, u64, i64) = rt::zmij32_digits(ieee_exp, ieee_mant);
    let (p0, p1, p2, len): (u64, u64, u64, u64) =
        rt::dbx_layout(d0, d1, 0, klen, e.wrapping_add(klen as i64), 16, 3, false);
    let (w0, w1, w2, total): (u64, u64, u64, u64) = rt::dbx_sign(neg, p0, p1, p2, len);
    rt::dbx_push_packed(s, w0, w1, w2, total);
}

// std/text/float.blood
/// Appends `x` at `f32` width with exactly `decimals` digits after the point, rounding ties to
/// even. Every `f32` is an exact `f64`, so this is [[std.text.push_f64_ties_even]] on the widened
/// value: the same rounding, sign, `-0.0`, NaN and infinity forms, bit for bit.
pub fn push_f32_ties_even(s: &mut Str, x: f32, decimals: u8) {
    assert!(decimals <= 18);
    rt::text::push_f64_ties_even(s, x as f64, decimals);
}

// std/text/float.blood
/// Appends `x` with exactly `decimals` digits after the point (none and no point when 0),
/// rounding its exact value half away from zero: `push_f64(mut s, 2.0 / 3.0, 2)` appends
/// `0.67`, and `1e300` all 301 digits. NaN appends `NaN` and infinities `inf` or `-inf`.
pub fn push_f64(s: &mut Str, x: f64, decimals: u8) {
    assert!(decimals <= 18);
    rt::push_f64_fixed_impl(s, x, decimals, false, FixedRound::HalfAway);
}

// std/text/float.blood
/// Appends `x` in scientific notation `d.ddde±dd` (no decimal point when `decimals` is 0;
/// lowercase `e`, explicit `+` or `-` exponent sign, and at least two zero-padded exponent
/// digits), matching C `%.Ne` (in the standard `"C"` locale), Python `f"{x:.Ne}"`, and Go `'e'`
/// in notation and layout only. Requires `decimals <= 18` and rounds `x`'s exact binary64 value
/// half away from zero (matching [[std.text.push_f64]]), where Python, Go, and C under default
/// IEEE-754 rounding round ties to even (C rounding mode and non-finite spelling can vary by
/// environment/implementation): `push_f64_sci(mut s, 2.5, 0)` appends `3e+00` (the default
/// ties-to-even formatters give `2e+00`), `push_f64_sci(mut s, 1234.5, 2)` appends `1.23e+03`,
/// `9.5` with `0` appends `1e+01`, `0.0` with `2` appends `0.00e+00`, and `-0.0` with `2` keeps
/// its sign (`-0.00e+00`). NaN and infinities append `NaN`, `inf`, or `-inf` (unlike Python `nan`,
/// typical C `nan`, or Go `+Inf`).
pub fn push_f64_sci(s: &mut Str, x: f64, decimals: u8) {
    assert!(decimals <= 18);
    let bits: u64 = x.to_bits();
    let neg: bool = (bits >> 63u64) != 0;
    let ieee_exp: u64 = (bits >> 52u64) & 0x7ff;
    let ieee_mant: u64 = bits & 0x000f_ffff_ffff_ffff;
    if ieee_exp == 0x7ff {
        rt::push_f64_special(s, neg, ieee_mant);
        return;
    }
    let d: u64 = decimals as u64;
    if ieee_exp == 0 && ieee_mant == 0 {
        rt::push_sci_formatted(s, neg, 0, d, 0);
        return;
    }
    let is_sub: bool = ieee_exp == 0;
    let k: i64 = if is_sub {
        -1074
    } else {
        (ieee_exp as i64).wrapping_sub(1075)
    };
    let m: u64 = if is_sub {
        ieee_mant
    } else {
        ieee_mant | 0x0010_0000_0000_0000
    };
    let lz: u64 = if is_sub { m.leading_zeros() as u64 } else { 11 };
    let m64: u64 = m.wrapping_shl(lz as u32);
    let e2: i64 = k.wrapping_add(63).wrapping_sub(lz as i64);
    let mut exp10: i64 = rt::sci_floor_log10_pow2(e2);
    let neg_t: i64 = (-1i64).wrapping_sub(exp10);
    if rt::dbx_floor_log2_pow10(neg_t).wrapping_add(e2) == -1 {
        let (thi, tlo): (u64, u64) = rt::sci_scale_128(m64, neg_t);
        if (thi >> 63u64) != 0
            || (thi == 0x7fff_ffff_ffff_ffff
                && tlo == u64::MAX
                && rt::sci_ge_half(m, k, neg_t, 1, 0))
        {
            exp10 = exp10.wrapping_add(1);
        }
    }
    let sc: i64 = (d as i64).wrapping_sub(exp10);
    let q: u64 = if sc > 326 {
        rt::sci_round_subnormal_big(m, k, sc as u64)
    } else {
        let (hi, lo): (u64, u64) = rt::sci_scale_128(m64, sc);
        let r: u64 = 126i64
            .wrapping_sub(rt::dbx_floor_log2_pow10(sc))
            .wrapping_sub(e2) as u64;
        let q0: u64 = rt::sci_round_128(hi, lo, r);
        let lo1: u64 = lo.wrapping_add(1);
        let hi1: u64 = hi.wrapping_add((if lo1 == 0 { 1 } else { 0 }));
        if q0 == rt::sci_round_128(hi1, lo1, r) {
            q0
        } else if rt::sci_ge_half(m, k, sc, q0, 1) {
            q0.wrapping_add(1)
        } else {
            q0
        }
    };
    rt::push_sci_formatted(s, neg, q, d, exp10);
}

// std/text/float.blood
/// Appends the shortest decimal that `std.num.parse_f64` reads back as exactly `x`, and of
/// those the nearest: `0.1`, `100.0`, `0.0001`, `1.5e-7`, `1e16`, `-0.0`. Plain while the point
/// is within 16 digits left or 4 zeros right of the first digit, else `d.ddde±N`; NaN appends
/// `NaN` and infinities `inf` or `-inf`. Every finite result is also a JSON number.
pub fn push_f64_shortest(s: &mut Str, x: f64) {
    rt::push_f64_ryu(s, x, ShortestStyle::PointZero);
}

// std/text/float.blood
/// Appends the shortest decimal that reads back as exactly `x`, like [[std.text.push_f64_shortest]],
/// but without the trailing `.0` of an integral value: `42`, `0`, `-0`, `1000000000000000`.
/// Fractional and scientific spellings, `NaN`, `inf`, and `-inf` are unchanged, so `1.5e-7`
/// stays scientific and every finite result still parses back to `x`.
pub fn push_f64_shortest_compact(s: &mut Str, x: f64) {
    rt::push_f64_ryu(s, x, ShortestStyle::Compact);
}

// std/text/float.blood
/// Appends `x` with exactly `decimals` digits after the point (none and no point when 0),
/// rounding its exact binary64 value to the nearest digit with ties to even (matching Python's
/// `format(x, ".nf")`): `push_f64_ties_even(mut s, 12.25, 1)` appends `12.2`, `0.125` with `2`
/// appends `0.12`, and `12.75` with `1` appends `12.8`. NaN appends `NaN`, infinities append
/// `inf` or `-inf`, and `-0.0` (as well as negative values that round to zero, such as `-0.5` at
/// `0` decimals) keeps its leading `-`.
pub fn push_f64_ties_even(s: &mut Str, x: f64, decimals: u8) {
    assert!(decimals <= 18);
    rt::push_f64_fixed_impl(s, x, decimals, false, FixedRound::TiesEven);
}

// std/text/float.blood
/// Appends `x` with `decimals` places after the point, then drops the trailing zeros and a point
/// left with nothing after it: `push_f64_trimmed(mut s, 2.5, 3)` appends `2.5` and `2.0` appends
/// `2`. The digits are [[std.text.push_f64]]'s rounded ones, so plain fixed-point text comes out
/// without an exponent; NaN and the infinities hold no point and are appended whole. A negative
/// value that rounds to zero is `-0`.
pub fn push_f64_trimmed(s: &mut Str, x: f64, decimals: u8) {
    assert!(decimals <= 18);
    rt::push_f64_fixed_impl(s, x, decimals, true, FixedRound::HalfAway);
}

// std/text/ops.blood
/// Appends `x` in lowercase hexadecimal, zero-filled to at least `width` digits:
/// `push_hex_u64(mut s, 31, 4)` appends `001f`. Pure-SWAR into a 16-byte stack array (0 heap allocs).
pub fn push_hex_u64(s: &mut Str, x: u64, width: u64) {
    rt::push_hex_u64_alpha(s, x, width, 39);
}

// std/text/ops.blood
/// Appends `x` in uppercase hexadecimal, zero-filled to at least `width` digits:
/// `push_hex_u64_upper(mut s, 31, 4)` appends `001F`. Pure-SWAR into a 16-byte stack array (0 heap allocs).
pub fn push_hex_u64_upper(s: &mut Str, x: u64, width: u64) {
    rt::push_hex_u64_alpha(s, x, width, 7);
}

// std/text/fmt.blood
/// Appends `x` in decimal, with a `-` when negative, sharing [[std.text.push_u64]]'s SWAR and
/// stack-buffered SSO paths with zero Arena or intermediate heap allocations.
pub fn push_i64(s: &mut Str, x: i64) {
    if x < 0 {
        let mag: u64 = rt::i64_::unsigned_abs(x);
        if mag >= 10000000000000000 {
            let mut buf: [u8; 32] = [0u8; 32];
            let _ = rt::swar_write_20(&mut buf, mag);
            // Keep two branchless magnitude compares instead of `trailing_zeros`: they run in
            // parallel with `swar_pack_4x8` (7 insns, 0 branches) with no SIMD-to-GPR dependency.
            // Keep two branchless magnitude compares instead of `trailing_zeros`: they run in
            // parallel with `swar_pack_4x8` (7 insns, 0 branches) with no SIMD-to-GPR dependency.
            let off: u64 = u64::wrapping_add(
                (if mag < 1_000_000_000_000_000_000 {
                    1
                } else {
                    0
                }),
                (if mag < 100_000_000_000_000_000 { 1 } else { 0 }),
            );
            buf[off as usize] = 45;
            s.push_str(rt::raw_str_view(&buf[off as usize..20]));
            return;
        }
        if mag < 100 {
            if mag < 10 {
                let p: u64 = mag << 1u64;
                rt::push_static_slice(s, &rt::NEG_ONES_STR, p, p.wrapping_add(2));
            } else {
                let p: u64 = mag.wrapping_sub(10).wrapping_mul(3);
                rt::push_static_slice(s, &rt::NEG_TENS_STR, p, p.wrapping_add(3));
            }
            return;
        }
        let mut dst: [u8; 24] = [0u8; 24];
        let dlen: u64 = rt::text::decimal_len(mag);
        if mag >= 100000000 {
            let (d0, d1): (u64, u64) = rt::swar_digits_16(mag, dlen);
            store_u64_le(&mut dst, 0, 45 | (d0 << 8u64));
            store_u64_le(&mut dst, 8, (d0 >> 56u64) | (d1 << 8u64));
            store_u64_le(&mut dst, 16, d1 >> 56u64);
        } else {
            let d0: u64 =
                rt::swar_pack_8(mag as u32).wrapping_shr((8u64.wrapping_sub(dlen) << 3u64) as u32);
            store_u64_le(&mut dst, 0, 45 | (d0 << 8u64));
            store_u64_le(&mut dst, 8, d0 >> 56u64);
        }
        let len: u64 = dlen.wrapping_add(1);
        s.push_str(rt::raw_str_view(&dst[..len as usize]));
    } else {
        rt::text::push_u64(s, x as u64);
    }
}

// std/text/fmt.blood
/// Appends `x`, then enough `fill` that the two together are at least `width` scalars long:
/// `push_pad_end(mut s, "hi", 5, Char(32))` appends `hi   `.
pub fn push_pad_end(s: &mut Str, x: &str, width: u64, fill: u32) {
    let xlen: u64 = x.len() as u64;
    if xlen == 0 {
        if width > 0 {
            rt::push_scalar_repeat(s, fill, width);
        }
        return;
    }
    let xb = x.as_bytes();
    let have: u64 = if xlen <= 23 {
        rt::char_count_short(xb, xlen)
    } else {
        rt::text::char_count(x)
    };
    if have < width {
        let pad: u64 = width.wrapping_sub(have);
        if fill < 128 && pad <= 23 && xlen <= 23u64.wrapping_sub(pad) {
            let mut tmp: [u8; 24] = [fill as u8; 24];
            rt::copy_bytes_range(&mut tmp, 0, xb, 0, xlen);
            s.push_str(rt::raw_str_view(&tmp[..xlen.wrapping_add(pad) as usize]));
            return;
        }
    }
    s.push_str(x);
    if have < width {
        rt::push_scalar_repeat(s, fill, width.wrapping_sub(have));
    }
}

// std/text/fmt.blood
/// Appends `x`, after enough `fill` that the two together are at least `width` scalars long:
/// `push_pad_start(mut s, "7", 3, Char(48))` appends `007`.
pub fn push_pad_start(s: &mut Str, x: &str, width: u64, fill: u32) {
    let xlen: u64 = x.len() as u64;
    if xlen == 0 {
        if width > 0 {
            rt::push_scalar_repeat(s, fill, width);
        }
        return;
    }
    let xb = x.as_bytes();
    let have: u64 = if xlen <= 23 {
        rt::char_count_short(xb, xlen)
    } else {
        rt::text::char_count(x)
    };
    if have < width {
        let pad: u64 = width.wrapping_sub(have);
        if fill < 128 && pad <= 23 && xlen <= 23u64.wrapping_sub(pad) {
            let mut tmp: [u8; 24] = [fill as u8; 24];
            rt::copy_bytes_range(&mut tmp, pad, xb, 0, xlen);
            s.push_str(rt::raw_str_view(&tmp[..pad.wrapping_add(xlen) as usize]));
            return;
        }
        rt::push_scalar_repeat(s, fill, pad);
    }
    s.push_str(x);
}

// std/text/ops.blood
/// Appends one table row: each of `cells` left-aligned to its entry in `widths`, two spaces between
/// columns, then a newline. The last cell is not padded, and a cell with no width is written as it
/// is.
pub fn push_row(s: &mut Str, cells: &Vec<Str>, widths: &Vec<u64>) {
    let sp64 = &rt::PAD_SPACES_64;
    let n: u64 = cells.len() as u64;
    let wlen: u64 = widths.len() as u64;
    for i in 0..n {
        let cell = &cells[i as usize];
        s.push_str(cell);
        if i + 1 < n {
            let have: u64 = rt::text::char_count(cell);
            let want: u64 = if i < wlen { widths[i as usize] } else { 0 };
            let pad: u64 = (if want > have { want - have } else { 0 }) + 2;
            rt::push_view_chunks(s, sp64, pad);
        }
    }
    s.push_str("\n");
}

// std/text.blood
/// Appends the UTF-8 encoding of `c` (1 to 4 bytes). A surrogate (`0xD800..=0xDFFF`) or a value
/// past `U+10FFFF` appends `U+FFFD`, matching [[std.text.from_scalar]] and
/// [[std.bytes.Bytes.push_scalar]]. ASCII values go through [[std.text.push_byte]].
#[inline]
pub fn push_scalar(s: &mut Str, c: u32) {
    if c < 128 {
        rt::text::push_byte(s, c as u8);
    } else {
        s.push_str(&rt::text::from_scalar(c));
    }
}

// std/text/fmt.blood
/// Appends `x` in decimal with zero Arena or heap allocation: `< 100` slices [[DEC_PAIRS_STR]] at
/// the call site; larger values call the shared [[push_u64_large]].
#[inline]
pub fn push_u64(s: &mut Str, x: u64) {
    if x < 100 {
        let p: u64 = x << 1u64;
        let lo: u64 = if x < 10 { p.wrapping_add(1) } else { p };
        let table = &rt::DEC_PAIRS_STR;
        let d = &table[lo as usize..p.wrapping_add(2) as usize];
        s.push_str(d);
    } else {
        rt::push_u64_large(s, x);
    }
}

// std/text/fmt.blood
/// Appends `x` in decimal, left-padded with `fill` to `width` scalars:
/// `push_u64_pad_start(mut s, 7, 3, Char(48))` appends `007`.
pub fn push_u64_pad_start(s: &mut Str, x: u64, width: u64, fill: u32) {
    if fill == 48 && width <= 16 {
        if width == 0 || x >= rt::DEC_POW10[width as usize] {
            rt::text::push_u64(s, x);
            return;
        }
        if width <= 8 {
            let w: u64 =
                rt::swar_pack_8(x as u32).wrapping_shr((8u64.wrapping_sub(width) << 3u64) as u32);
            rt::dbx_push_packed(s, w, 0, 0, width);
            return;
        }
        let (w0, w1): (u64, u64) = rt::swar_digits_16(x, width);
        rt::dbx_push_packed(s, w0, w1, 0, width);
        return;
    }
    let n: u64 = rt::text::decimal_len(x);
    if n >= width {
        rt::text::push_u64(s, x);
    } else if fill < 128 && width <= 39 {
        let mut out: [u8; 40] = [fill as u8; 40];
        let _ = rt::text::write_decimal(&mut out, width.wrapping_sub(n), x);
        if width <= 23 {
            s.push_str(rt::raw_str_view(&out[..width as usize]));
        } else {
            s.push_str(rt::raw_str_view(&out[..16]));
            s.push_str(rt::raw_str_view(&out[16..width as usize]));
        }
    } else if fill < 128 {
        rt::push_ascii_repeat(s, fill as u8, width.wrapping_sub(n));
        rt::text::push_u64(s, x);
    } else {
        let mut digits: Str = Str::new();
        rt::text::push_u64(&mut digits, x);
        rt::text::push_pad_start(s, &digits, width, fill);
    }
}

// std/text.blood
/// Validates `bytes` as UTF-8 and appends them to `s`, or fails with `std.Malformed { at }` at
/// the first invalid byte without modifying `s`. Pure and `const`-evaluable: slices up to 46
/// bytes (two inline SSO chunks) append via [[push_utf8_sso_chunks]] with no temporary heap
/// string, while longer slices stage through one owned copy (matching [[std.text.from_utf8_slice]]).
pub fn push_utf8(s: &mut Str, bytes: &[u8]) -> Result<(), Malformed> {
    if bytes.is_empty() {
        return Ok(());
    }
    rt::bytes::validate_utf8(bytes)?;
    if bytes.len() <= 46 {
        rt::push_utf8_sso_chunks(s, bytes);
        Ok(())
    } else {
        s.push_str(rt::raw_str_view(bytes));
        Ok(())
    }
}

// std/text.blood
/// Decodes `bytes` as Windows-1252 (WHATWG Encoding Standard) and appends the resulting UTF-8
/// to `s`. Uses the same total mapping as [[std.text.from_windows_1252]]. Pure and
/// `const`-evaluable: outputs up to 23 UTF-8 bytes stay inline with no temporary allocation,
/// while longer outputs stage through one exact-sized owned copy (matching [[std.text.push_utf8]]).
#[inline]
pub fn push_windows_1252(s: &mut Str, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    s.push_str(&rt::text::from_windows_1252(bytes));
}

// std/text.blood
/// `s` repeated `n` times in one exact allocation, using word-broadcast fills for 1/2/4/8-byte
/// patterns (`total >= 8`) and O(log n) doubling copies otherwise. Pure (no `Arena`) for `par_map`.
pub fn repeat(s: &str, n: u64) -> Str {
    let slen: u64 = s.len() as u64;
    if n == 0 || slen == 0 {
        return Str::new();
    }
    if n == 1 {
        return rt::owned(&s);
    }
    let total: u64 = slen * n;
    // Keep <= 23-byte results inline via raw_str_view (which copies into an owned str, 0 allocs).
    // tmp holds 24 bytes (>= total <= 23), covering up to three 8-byte word stores.
    // Keep <= 23-byte results inline via raw_str_view (which copies into an owned str, 0 allocs).
    // tmp holds 24 bytes (>= total <= 23), covering up to three 8-byte word stores.
    if total <= 23 {
        let mut tmp: [u8; 24] = [0u8; 24];
        let src = s.as_bytes();
        if slen == 1 || slen == 2 || slen == 4 || slen == 8 {
            let pat: u64 = rt::pattern_word_u64(src, slen);
            store_u64_le(&mut tmp, 0, pat);
            if total > 8 {
                store_u64_le(&mut tmp, 8, pat);
            }
            if total > 16 {
                store_u64_le(&mut tmp, 16, pat);
            }
        } else {
            let mut w: u64 = 0;
            while w < total {
                let mut k: u64 = 0;
                while k < slen {
                    tmp[(w + k) as usize] = src[k as usize];
                    k += 1;
                }
                w += slen;
            }
        }
        return Str::from(rt::raw_str_view(&tmp[..total as usize]));
    }
    let mut out: Vec<u8> = Vec::new();
    rt::grow_u8(&mut out, 0, total);
    if total >= 8 && (slen == 1 || slen == 2 || slen == 4 || slen == 8) {
        let src = s.as_bytes();
        let dst = &mut out[..total as usize];
        rt::fill_u64_pattern(dst, total, rt::pattern_word_u64(src, slen));
        return rt::text_into_str(out, total);
    }
    rt::bytes::buf_copy(&mut out, 0, s.as_bytes(), 0, slen);
    {
        let mut written: u64 = slen;
        loop {
            if written >= total {
                break;
            } else {
                let rem: u64 = total - written;
                let step: u64 = if written < rem { written } else { rem };
                rt::bytes::buf_copy_within(&mut out, written, 0, step);
                {
                    written = written + step;
                    continue;
                };
            }
        }
    }
    rt::text_into_str(out, total)
}

// std/text.blood
/// `s` with every `from` replaced by `to`, left to right without overlaps
/// (`replace("aaa", "aa", "b")` is `"ba"`); an empty, equal, or absent `from` returns `s`
/// without scanning or writing a replacement buffer.
#[inline(always)]
pub fn replace(s: &str, from: &str, to: &str) -> Str {
    let flen = from.len() as u64;
    if flen == 0 {
        return rt::owned(&s);
    }
    let tlen = to.len() as u64;
    if flen == 1 {
        let b0 = from.as_bytes()[0];
        if tlen == 1 {
            return rt::replace_1b_eq(s, b0, to.as_bytes()[0]);
        }
        if tlen == 0 {
            return rt::replace_1b_delete(s, b0);
        }
        return rt::replace_1b_grow(s, b0, to);
    }
    if tlen == flen {
        return rt::replace_eq(s, from, to);
    }
    if tlen < flen {
        return rt::replace_shrink(s, from, to);
    }
    rt::replace_grow(s, from, to)
}

// std/text.blood
/// `s` with every ASCII byte `from` replaced by the ASCII byte `to` and every other byte —
/// every non-ASCII UTF-8 byte a multi-byte scalar is made of included — copied unchanged in slice
/// runs: `"日本語/CAFÉ".replace_ascii_byte(47u8, 95u8)` is `"日本語_CAFÉ"`. Both bytes must be
/// ASCII, so this never asks [[std.text.push_byte]] for a byte its `b < 128` check would refuse.
pub fn replace_ascii_byte(s: &str, from: u8, to: u8) -> Str {
    assert!(from < 128 && to < 128);
    if from == to {
        return rt::owned(&s);
    }
    let n: u64 = s.len() as u64;
    let first: u64 = rt::text::find_byte_in(s, 0, n, from);
    if first == n {
        return rt::owned(&s);
    }
    rt::replace_byte_str(s.as_bytes(), n, from, to)
}

// std/text.blood
pub fn rfind(s: &str, needle: &str) -> Result<u64, NotFound> {
    if needle.len() > s.len() {
        Err(NotFound {})
    } else if needle.is_empty() {
        Ok(s.len() as u64)
    } else if needle.len() == 1 {
        let at: u64 = rt::rfind_byte(s, s.len() as u64, needle.as_bytes()[0]);
        if at == s.len() as u64 {
            Err(NotFound {})
        } else {
            Ok(at)
        }
    } else if needle.len() < 16 {
        let first: u8 = needle.as_bytes()[0];
        let tail_off: u64 = needle.len() as u64 - 1;
        let last_b: u8 = needle.as_bytes()[tail_off as usize];
        Ok({
            let mut lim: u64 = s.len() as u64 - needle.len() as u64 + 1;
            loop {
                let at: u64 = rt::rfind_byte(s, lim, first);
                if at == lim {
                    return Err(NotFound {});
                } else if s.as_bytes()[(at + tail_off) as usize] == last_b
                    && rt::text::matches_at(s, at, needle)
                {
                    break at;
                } else {
                    {
                        lim = at;
                        continue;
                    };
                }
            }
        })
    } else {
        let first: u8 = needle.as_bytes()[0];
        let tail_off: u64 = needle.len() as u64 - 1;
        let last_b: u8 = needle.as_bytes()[tail_off as usize];
        let mut rejects: u64 = 0;
        Ok({
            let mut lim: u64 = s.len() as u64 - needle.len() as u64 + 1;
            loop {
                let at: u64 = rt::rfind_byte(s, lim, first);
                if at == lim {
                    return Err(NotFound {});
                } else if s.as_bytes()[(at + tail_off) as usize] == last_b
                    && rt::text::matches_at(s, at, needle)
                {
                    break at;
                } else {
                    if s.as_bytes()[(at + tail_off) as usize] == last_b {
                        rejects += 1;
                        if rejects >= 16 {
                            match rt::rfind_kmp_rev(s.as_bytes(), needle.as_bytes(), at) {
                                Some(pos) => break pos,
                                None => return Err(NotFound {}),
                            }
                        }
                    }
                    {
                        lim = at;
                        continue;
                    };
                }
            }
        })
    }
}

// std/text.blood
/// One past the last byte offset before `to` where `pred` is false, or `0` when every byte before
/// `to` passes (`to` clamped to `s.len`). Walks UTF-8 bytes, not Unicode scalars.
pub fn rskip_bytes(s: &str, to: u64, mut pred: impl FnMut(u8) -> bool) -> u64 {
    let end: u64 = if to < s.len() as u64 {
        to
    } else {
        s.len() as u64
    };
    'find_1: {
        for k in 0..end {
            if !pred(s.as_bytes()[(end - 1 - k) as usize]) {
                break 'find_1 end - k;
            }
        }
        0
    }
}

// std/text/split.blood
/// `s` split around its last `sep`. An empty `sep` matches at `s.len`, returning
/// `Pair { before: s, after: "" }` (mirroring [[std.text.split_once]] via [[std.text.rfind]]).
pub fn rsplit_once(s: &str, sep: &str) -> Result<Pair, NotFound> {
    let at: u64 = rt::text::rfind(s, sep)?;
    let sb = s.as_bytes();
    // Both `s` and `sep` are valid UTF-8, so byte match bounds fall on scalar boundaries.
    // Both `s` and `sep` are valid UTF-8, so byte match bounds fall on scalar boundaries.
    Ok(Pair {
        before: Str::from(&s[..at as usize]),
        after: Str::from(&s[(at + sep.len() as u64) as usize..s.len()]),
    })
}

// std/unicode.blood
/// The scalar whose UTF-8 encoding starts at byte `at`: `std.text.decode_char`'s, as a number.
pub fn scalar_at(s: &str, at: u64) -> u32 {
    rt::text::decode_char(s, at).c
}

// std/text/utf8.blood
/// The scalar the payload bits `c` spell, or `U+FFFD`: `want` is the sequence the lead byte declares,
/// `len` the bytes that are there, `c` their payload bits assembled, and `whole` whether every
/// continuation byte was one. A whole sequence below its width's least scalar (overlong), a
/// UTF-16 surrogate, or a code point past `U+10FFFF` is no scalar, so the `Char` this answers
/// always keeps its invariant. A sequence shorter or longer than declared (`len != want`) also
/// returns `U+FFFD`, so an EOF-truncated sequence never fabricates a low scalar from partial bits.
#[inline]
pub fn scalar_char(want: u64, len: u64, c: u32, whole: bool) -> u32 {
    let least: u32 = if want == 1 {
        0
    } else if want == 2 {
        128
    } else if want == 3 {
        2048
    } else {
        65536
    };
    let scalar: bool = whole
        && want >= 1
        && want <= 4
        && c <= 1114111
        && (c < 55296 || c > 57343)
        && len == want
        && c >= least;
    rt::text::Char(if scalar { c } else { 65533 })
}

// std/text/utf8.blood
/// Bytes in the UTF-8 encoding that starts with `lead`: 1, 2, 3 or 4, from the leading byte
/// alone, so a scan can step one scalar at a time.
#[inline]
pub fn scalar_len(lead: u8) -> u64 {
    if lead < 128 {
        1
    } else if lead < 224 {
        2
    } else if lead < 240 {
        3
    } else {
        4
    }
}

// std/text.blood
/// First byte offset at or after `from` where `pred` is false, or `s.len` when every remaining
/// byte passes (or `from >= s.len`). Walks UTF-8 bytes, not Unicode scalars.
pub fn skip_bytes(s: &str, from: u64, mut pred: impl FnMut(u8) -> bool) -> u64 {
    {
        let mut i: u64 = from;
        loop {
            if i >= s.len() as u64 {
                break s.len() as u64;
            } else if !pred(s.as_bytes()[i as usize]) {
                break i;
            } else {
                {
                    i = i + 1;
                    continue;
                };
            }
        }
    }
}

// std/text/split.blood
/// The parts of `s` between each `sep`, in order: `n` separators give `n + 1` parts, empty
/// ones included. An empty `sep` gives `s` alone: `split("a,,b", ",")` is `[a, "", b]`.
/// `split_whitespace` skips runs of whitespace instead of keeping empty parts.
pub fn split(s: &str, sep: &str) -> Vec<Str> {
    if sep.is_empty() {
        let mut parts: Vec<Str> = Vec::with_capacity(1);
        parts.push(rt::owned(&s));
        return parts;
    }
    let n: u64 = s.len() as u64;
    let single: bool = sep.len() == 1;
    let b: u8 = sep.as_bytes()[0];
    let first: u64 = rt::find_sep_end(s, 0, n, sep, single, b);
    if first == n {
        let mut parts: Vec<Str> = Vec::with_capacity(1);
        parts.push(rt::owned(&s));
        return parts;
    }
    if single {
        return rt::split_single_byte(s, b, n, first);
    }
    let cap: u64 = if n >= 32 { 8 } else { 4 };
    let sb = s.as_bytes();
    let mut parts: Vec<Str> = Vec::with_capacity(cap as usize);
    // Both `s` and `sep` are valid UTF-8, so substring match bounds fall on scalar boundaries.
    // Both `s` and `sep` are valid UTF-8, so substring match bounds fall on scalar boundaries.
    parts.push(Str::from(&s[..first as usize]));
    let mut start: u64 = first.wrapping_add(sep.len() as u64);
    loop {
        let at: u64 = rt::find_sep_end(s, start, n, sep, false, b);
        parts.push(Str::from(&s[start as usize..at as usize]));
        if at == n {
            break;
        }
        start = at.wrapping_add(sep.len() as u64);
    }
    parts
}

// std/text/split.blood
/// `s` split around its first `sep`.
pub fn split_once(s: &str, sep: &str) -> Result<Pair, NotFound> {
    let at: u64 = rt::text::find(s, sep)?;
    let sb = s.as_bytes();
    // Both `s` and `sep` are valid UTF-8, so byte match bounds fall on scalar boundaries.
    // Both `s` and `sep` are valid UTF-8, so byte match bounds fall on scalar boundaries.
    Ok(Pair {
        before: Str::from(&s[..at as usize]),
        after: Str::from(&s[(at + sep.len() as u64) as usize..s.len()]),
    })
}

// std/text/split.blood
/// `s` at each `sep`, as zero-copy `view str` slices: [[std.text.split]] is the owned
/// form. The vector's spine grows with the parts; no part copies a byte, so the caller keeps
/// `s` alive as long as it reads them. `sep` is given up rather than lent: a returned holder
/// borrows every non-`move` parameter, so a lent separator would make
/// `line.split_views(",")` refuse a literal that dies with the call (`split` keeps its own).
pub fn split_views(s: &str, sep: Str) -> Vec<&str> {
    if sep.is_empty() {
        let mut out = Vec::new();
        let seg = &s[..s.len()];
        out.push(seg);
        out
    } else {
        let single: bool = sep.len() == 1;
        let b: u8 = sep.as_bytes()[0];
        let n: u64 = s.len() as u64;
        // Match split_single_byte's 256-byte count_byte pre-reserve threshold.
        // Match split_single_byte's 256-byte count_byte pre-reserve threshold.
        let cap: u64 = if single && n >= 256 {
            let sb = s.as_bytes();
            rt::bytes::count_byte(sb, b).wrapping_add(1)
        } else {
            0
        };
        let mut out = Vec::with_capacity(cap as usize);
        let mut start: u64 = 0;
        if single {
            // A 1-byte UTF-8 separator is ASCII (0..=127), so every match lies on a char boundary.
            // A 1-byte UTF-8 separator is ASCII (0..=127), so every match lies on a char boundary.
            let sb = s.as_bytes();
            let mut i: u64 = 0;
            if sb.len() as u64 == n && n >= 64 {
                let lim: u64 = n.wrapping_sub(64);
                while i <= lim {
                    let w7_: &[_; 64] = rt::window(sb, i);
                    let v0: U8x32 = U8x32::load(w7_, 0);
                    let v1: U8x32 = U8x32::load(w7_, 32);
                    let mut m: u64 = v0.eq(U8x32::splat(b)).bitmask() as u64
                        | ((v1.eq(U8x32::splat(b)).bitmask() as u64) << 32u64);
                    while m != 0 {
                        let hit: u64 = i.wrapping_add(m.trailing_zeros() as u64);
                        let seg = &s[start as usize..hit as usize];
                        out.push(seg);
                        start = hit.wrapping_add(1);
                        m = m & m.wrapping_sub(1);
                    }
                    i = i.wrapping_add(64);
                }
            }
            while i < n {
                let hit: u64 = rt::bytes::find_byte(sb, i, n, b);
                if hit >= n {
                    break;
                }
                let seg = &s[start as usize..hit as usize];
                out.push(seg);
                start = hit.wrapping_add(1);
                i = hit.wrapping_add(1);
            }
            let seg = &s[start as usize..n as usize];
            out.push(seg);
        } else {
            loop {
                let at: u64 = rt::find_sep_end(s, start, n, &sep, false, b);
                let seg = &s[start as usize..at as usize];
                out.push(seg);
                if at == n {
                    break;
                }
                start = at.wrapping_add(sep.len() as u64);
            }
        }
        out
    }
}

// std/text/split.blood
/// The owned form of [[std.text.words_views]]: the same words, each copied, so the list outlives
/// `s`. Runs of ASCII whitespace never yield empty parts.
pub fn split_whitespace(s: &str) -> Vec<Str> {
    let n: u64 = s.len() as u64;
    if n == 0 {
        return Vec::new();
    }
    // Both `ws_mask64` (full-byte equality against ASCII-only `WS_LUT32`) and `is_ascii_space` match only bytes < 0x80.
    // Both `ws_mask64` (full-byte equality against ASCII-only `WS_LUT32`) and `is_ascii_space` match only bytes < 0x80.
    let sb = s.as_bytes();
    let mut out: Vec<Str> = Vec::with_capacity((if n >= 64 { 16 } else { 4 }) as usize);
    let mut i: u64 = 0;
    let mut in_w: bool = false;
    let mut ws_at: u64 = 0;
    if sb.len() as u64 == n && n >= 64 {
        let lim: u64 = n.wrapping_sub(64);
        let lut: U8x32 = U8x32::from_array(rt::WS_LUT32);
        let nib: U8x32 = U8x32::splat(15);
        while i <= lim {
            let ws: u64 = rt::ws_mask64(sb, i, lut, nib);
            if ws == 0 {
                if !in_w {
                    ws_at = i;
                    in_w = true;
                }
            } else if ws == 0xffff_ffff_ffff_ffff {
                if in_w {
                    out.push(Str::from(&s[ws_at as usize..i as usize]));
                    in_w = false;
                }
            } else {
                let nw: u64 = !ws;
                let mut tr: u64 = nw ^ ((nw << 1u64) | (if in_w { 1 } else { 0 }));
                while tr != 0 {
                    let pos: u64 = i.wrapping_add(tr.trailing_zeros() as u64);
                    if in_w {
                        out.push(Str::from(&s[ws_at as usize..pos as usize]));
                        in_w = false;
                    } else {
                        ws_at = pos;
                        in_w = true;
                    }
                    tr = tr & tr.wrapping_sub(1);
                }
            }
            i = i.wrapping_add(64);
        }
    }
    while i < n {
        if rt::text::is_ascii_space(sb[i as usize]) {
            if in_w {
                out.push(Str::from(&s[ws_at as usize..i as usize]));
                in_w = false;
            }
        } else if !in_w {
            ws_at = i;
            in_w = true;
        }
        i = i.wrapping_add(1);
    }
    if in_w {
        out.push(Str::from(&s[ws_at as usize..n as usize]));
    }
    out
}

// std/text/ops.blood
/// `s` cut at `sep` into at most `n` parts, the last holding the rest whole: `"k=a=b".splitn("=", 2)`
/// is `k` and `a=b`. An `n` of 0 gives no parts, and an empty `sep` gives `s` whole.
pub fn splitn(s: &str, sep: &str, n: u64) -> Vec<Str> {
    if n == 0 {
        return Vec::new();
    }
    let slen: u64 = sep.len() as u64;
    let total: u64 = s.len() as u64;
    if n == 1 || slen == 0 || slen > total {
        let mut parts: Vec<Str> = Vec::with_capacity(1);
        parts.push(rt::owned(&s));
        return parts;
    }
    let cap: u64 = if n < 8 { n } else { 8 };
    let mut parts: Vec<Str> = Vec::with_capacity(cap as usize);
    let hay = s.as_bytes();
    let mut at: u64 = 0;
    let limit: u64 = n.wrapping_sub(1);
    let mut count: u64 = 0;
    if slen == 1 {
        let b: u8 = sep.as_bytes()[0];
        while at < total {
            let rem: u64 = total.wrapping_sub(at);
            let rel: u64 = rt::bytes::find_byte(&hay[at as usize..total as usize], 0, rem, b);
            if rel >= rem {
                parts.push(Str::from(&s[at as usize..total as usize]));
                return parts;
            }
            let hit: u64 = at.wrapping_add(rel);
            parts.push(Str::from(&s[at as usize..hit as usize]));
            let next: u64 = hit.wrapping_add(1);
            count = count.wrapping_add(1);
            if count == limit {
                parts.push(Str::from(&s[next as usize..total as usize]));
                return parts;
            }
            at = next;
        }
    } else {
        let nd = sep.as_bytes();
        let max_hit: u64 = total.wrapping_sub(slen);
        while at < total {
            if at > max_hit {
                parts.push(Str::from(&s[at as usize..total as usize]));
                return parts;
            }
            let rem: u64 = total.wrapping_sub(at);
            let rel: u64 = rt::bytes::find(&hay[at as usize..total as usize], 0, rem, nd);
            if rel > max_hit.wrapping_sub(at) {
                parts.push(Str::from(&s[at as usize..total as usize]));
                return parts;
            }
            let hit: u64 = at.wrapping_add(rel);
            parts.push(Str::from(&s[at as usize..hit as usize]));
            let next: u64 = hit.wrapping_add(slen);
            count = count.wrapping_add(1);
            if count == limit {
                parts.push(Str::from(&s[next as usize..total as usize]));
                return parts;
            }
            at = next;
        }
    }
    parts.push(Str::new());
    parts
}

// std/text.blood
#[inline(always)]
pub fn starts_with(s: &str, prefix: &str) -> bool {
    rt::text::matches_at(s, 0, prefix)
}

// std/unicode.blood
/// The terminal cells `s` takes: the sum of its clusters' `grapheme_width`. Printable ASCII
/// is one cell a byte; ASCII controls take none.
#[inline]
pub fn str_width(s: &str) -> u64 {
    let n: u64 = s.len() as u64;
    if n <= 1 {
        return if n == 0 {
            0
        } else {
            let b: u8 = s.as_bytes()[0];
            if (b >= 32 && b < 127) || b >= 128 {
                1
            } else {
                0
            }
        };
    }
    rt::cells_between(s, 0, n)
}

// std/unicode.blood
/// The terminal cells bytes `from..to` of `s` take, measured as `str_width` measures, so a
/// frame can measure a range of a longer text without copying it. A cluster that runs past `to`
/// counts its full width, as in `cluster_in`.
#[inline]
pub fn str_width_range(s: &str, from: u64, to: u64) -> u64 {
    assert!(from <= to && to <= s.len() as u64 && rt::text::is_char_boundary(s, from));
    rt::cells_between(s, from, to)
}

// std/text.blood
/// `s` without its leading `prefix`, or `std.NotFound` when `s` doesn't start with it:
/// `"--flag".strip_prefix("--")` is `"flag"`, and an empty `prefix` gives `s` back. An owned
/// copy: a plain `-> str` result owns its bytes.
pub fn strip_prefix(s: &str, prefix: &str) -> Result<Str, NotFound> {
    if s.starts_with(prefix) {
        let sb = s.as_bytes();
        Ok(Str::from(&s[prefix.len()..s.len()]))
    } else {
        Err(NotFound {})
    }
}

// std/text.blood
/// `s` without its trailing `suffix`, or `std.NotFound` when `s` doesn't end with it:
/// `"notes.md".strip_suffix(".md")` is `"notes"`, and an empty `suffix` gives `s` back. An
/// owned copy, like [[std.text.strip_prefix]].
pub fn strip_suffix(s: &str, suffix: &str) -> Result<Str, NotFound> {
    if s.ends_with(suffix) {
        let sb = s.as_bytes();
        Ok(Str::from(&s[..s.len() - suffix.len()]))
    } else {
        Err(NotFound {})
    }
}

// std/text.blood
/// `s` without leading or trailing ASCII bytes where `pred` holds, as an owned copy.
/// Stops at any byte `>= 128`, so the range it copies is always valid UTF-8.
pub fn trim_bytes(s: &str, mut pred: impl FnMut(u8) -> bool) -> Str {
    let a: u64 = 'find_1: {
        for i in 0..s.len() as u64 {
            let c: u8 = s.as_bytes()[i as usize];
            if c >= 128 || !pred(c) {
                break 'find_1 i;
            }
        }
        s.len() as u64
    };
    let b: u64 = 'find_3: {
        for k in 0..s.len() as u64 - a {
            let c: u8 = s.as_bytes()[(s.len() as u64 - 1 - k) as usize];
            if c >= 128 || !pred(c) {
                break 'find_3 s.len() as u64 - k;
            }
        }
        a
    };
    let sb = s.as_bytes();
    // Both loops above break on `c >= 128`, so `a` and `b` are always scalar boundaries.
    // Both loops above break on `c >= 128`, so `a` and `b` are always scalar boundaries.
    Str::from(&s[a as usize..b as usize])
}

// std/text.blood
/// `s` without trailing ASCII whitespace. An owned copy, like [[std.text.trim_start]]; the
/// zero-copy form is [[std.text.trim_end_view]].
pub fn trim_end(s: &str) -> Str {
    let sb = s.as_bytes();
    Str::from(&s[..rt::ws_end(s, 0) as usize])
}

// std/text.blood
/// `s` without trailing ASCII whitespace, as a zero-copy `view str` of `s`, like
/// [[std.text.trim_start_view]].
pub fn trim_end_view(s: &str) -> &str {
    &s[..rt::ws_end(s, 0) as usize]
}

// std/text/ops.blood
/// `s` without the leading and trailing scalars that occur in `cut`: `"\"name\"".trim_matches("\"'")`
/// is `name`. An owned copy: a plain `-> str` result owns its bytes.
/// Uses a 128-bit ASCII bitset when `cut` is all-ASCII (UTF-8-exact since ASCII bytes never appear
/// inside multi-byte scalars) and falls back to scalar decoding otherwise.
pub fn trim_matches(s: &str, cut: &str) -> Str {
    let n: u64 = s.len() as u64;
    let clen: u64 = cut.len() as u64;
    if n == 0 || clen == 0 {
        return rt::owned(&s);
    }
    if clen == 1 {
        let c: u8 = cut.as_bytes()[0];
        if c < 128 {
            let mut lo: u64 = 0;
            while lo < n && s.as_bytes()[lo as usize] == c {
                lo = lo.wrapping_add(1);
            }
            let mut hi: u64 = n;
            while hi > lo && s.as_bytes()[hi.wrapping_sub(1) as usize] == c {
                hi = hi.wrapping_sub(1);
            }
            return rt::slice_owned_lossy(s, lo, hi);
        }
    }
    let mut lo_m: u64 = 0;
    let mut hi_m: u64 = 0;
    let mut ascii: bool = true;
    let mut j: u64 = 0;
    while j < clen {
        let b: u8 = cut.as_bytes()[j as usize];
        if b >= 128 {
            ascii = false;
            break;
        }
        let bit: u64 = 1u64 << (b as u64 & 63);
        if b < 64 {
            lo_m = lo_m | bit;
        } else {
            hi_m = hi_m | bit;
        }
        j = j.wrapping_add(1);
    }
    if ascii {
        let mut lo: u64 = 0;
        while lo < n && rt::ascii_mask_has(lo_m, hi_m, s.as_bytes()[lo as usize]) {
            lo = lo.wrapping_add(1);
        }
        let mut hi: u64 = n;
        while hi > lo && rt::ascii_mask_has(lo_m, hi_m, s.as_bytes()[hi.wrapping_sub(1) as usize]) {
            hi = hi.wrapping_sub(1);
        }
        return rt::slice_owned_lossy(s, lo, hi);
    }
    let lo: u64 = {
        let mut at: u64 = 0;
        loop {
            if at < n {
                let b: u8 = s.as_bytes()[at as usize];
                if (b & 192) == 128 {
                    break at;
                }
                let end: u64 = at.wrapping_add(rt::text::decode_char(s, at).len);
                if end.wrapping_sub(at) == rt::text::scalar_len(b)
                    && rt::cut_contains_range(cut, s, at, end)
                {
                    {
                        at = end;
                        continue;
                    };
                } else {
                    break at;
                }
            } else {
                break at;
            }
        }
    };
    rt::trim_matches_end_utf8(s, cut, lo)
}

// std/text.blood
/// `s` without leading ASCII whitespace. An owned copy: a plain `-> str` result owns its
/// bytes; [[std.text.trim_start_view]] is the zero-copy form.
pub fn trim_start(s: &str) -> Str {
    let sb = s.as_bytes();
    Str::from(&s[rt::ws_start(s) as usize..s.len()])
}

// std/text.blood
/// `s` without leading ASCII whitespace, as a zero-copy `view str` of `s`: the caller keeps
/// `s` alive for as long as it reads the view. The owned form is [[std.text.trim_start]].
pub fn trim_start_view(s: &str) -> &str {
    &s[rt::ws_start(s) as usize..s.len()]
}

// std/text.blood
/// `s` without leading or trailing ASCII whitespace, as a zero-copy `view str` of `s` (16
/// bytes, `{ ptr, len }`): no byte is copied and no buffer is allocated. The owned form is
/// [[std.text.trim]].
pub fn trim_view(s: &str) -> &str {
    let start: u64 = rt::ws_start(s);
    &s[start as usize..rt::ws_end(s, start) as usize]
}

// std/unicode.blood
/// Generated from Unicode 18.0.0, with the rest of this file; do not edit by hand.
/// Grapheme tables: 4224 + 13571 bytes; case tables: 3916 + 8270 + 1764 bytes.
///
/// The Unicode version the tables come from.
pub fn unicode_version() -> Str {
    Str::lit("18.0.0")
}

// std/text/case.blood
/// `s` with every scalar in its simple uppercase form ([[std.text.upper_char]]): `"äbc"` is
/// `"ÄBC"` and `"ß"` stays `"ß"`, since no single scalar uppercases it, where Unicode's full
/// mapping would give `"SS"`. Byte length can change (`i` is one byte, `İ` is two).
#[inline]
pub fn upper(s: &str) -> Str {
    rt::map_case(s, true)
}

// std/unicode.blood
/// `c`'s simple uppercase mapping (UnicodeData.txt), or `c` when it has none.
#[inline]
pub fn upper_char(c: u32) -> u32 {
    if c >= 97 && c <= 122 {
        rt::text::Char(c - 32)
    } else if c < 128 {
        c
    } else {
        rt::text::Char(rt::case_map(c, 1))
    }
}

// std/text.blood
/// Maps a single Windows-1252 byte to its Unicode scalar value under the WHATWG Encoding
/// Standard: `0x00..=0x7F` and `0xA0..=0xFF` keep their numeric value, `0x80..=0x9F` uses the
/// Windows-1252 table, and the five unassigned C1 bytes (`0x81`, `0x8D`, `0x8F`, `0x90`, `0x9D`)
/// map to `U+0081`, `U+008D`, `U+008F`, `U+0090`, and `U+009D` so the mapping is total (matching
/// browsers and `encoding_rs`). Pure and `const`-evaluable.
#[inline]
pub fn windows_1252_char(b: u8) -> u32 {
    if b >= 0x80 && b < 0xA0 {
        rt::text::Char(rt::WIN1252_C1[(b - 0x80) as u64 as usize] as u32)
    } else {
        rt::text::Char(b as u32)
    }
}

// std/text/split.blood
/// The words of `s` as zero-copy `view str` slices: the borrowed form of
/// [[std.text.split_whitespace]], as [[std.text.split_views]] is to [[std.text.split]].
/// The vector's spine grows with the words; no word copies a byte.
pub fn words_views(s: &str) -> Vec<&str> {
    let n: u64 = s.len() as u64;
    if n == 0 {
        return Vec::new();
    }
    let sb = s.as_bytes();
    let mut out = Vec::with_capacity((if n >= 64 { 16 } else { 4 }) as usize);
    let mut i: u64 = 0;
    let mut in_w: bool = false;
    let mut ws_at: u64 = 0;
    if sb.len() as u64 == n && n >= 64 {
        let lim: u64 = n.wrapping_sub(64);
        let lut: U8x32 = U8x32::from_array(rt::WS_LUT32);
        let nib: U8x32 = U8x32::splat(15);
        while i <= lim {
            let ws: u64 = rt::ws_mask64(sb, i, lut, nib);
            if ws == 0 {
                if !in_w {
                    ws_at = i;
                    in_w = true;
                }
            } else if ws == 0xffff_ffff_ffff_ffff {
                if in_w {
                    let seg = &s[ws_at as usize..i as usize];
                    out.push(seg);
                    in_w = false;
                }
            } else {
                let nw: u64 = !ws;
                let mut tr: u64 = nw ^ ((nw << 1u64) | (if in_w { 1 } else { 0 }));
                while tr != 0 {
                    let pos: u64 = i.wrapping_add(tr.trailing_zeros() as u64);
                    if in_w {
                        let seg = &s[ws_at as usize..pos as usize];
                        out.push(seg);
                        in_w = false;
                    } else {
                        ws_at = pos;
                        in_w = true;
                    }
                    tr = tr & tr.wrapping_sub(1);
                }
            }
            i = i.wrapping_add(64);
        }
    }
    while i < n {
        if rt::text::is_ascii_space(sb[i as usize]) {
            if in_w {
                let seg = &s[ws_at as usize..i as usize];
                out.push(seg);
                in_w = false;
            }
        } else if !in_w {
            ws_at = i;
            in_w = true;
        }
        i = i.wrapping_add(1);
    }
    if in_w {
        let seg = &s[ws_at as usize..n as usize];
        out.push(seg);
    }
    out
}

// std/text/fmt.blood
/// Writes the decimal digits that fit starting at `at`. Returns the logical end even if
/// the output is short (an empty output therefore measures the encoding).
#[inline]
pub fn write_decimal(out: &mut [u8], at: u64, x: u64) -> u64 {
    if at <= out.len() as u64 && (out.len() as u64).wrapping_sub(at) >= 20 {
        return rt::write_decimal_fit20(out, at, x, false);
    }
    if x >= 10000000000000000 {
        return rt::write_decimal_hi(out, at, x);
    }
    if x < 100000000 {
        if x < 100 {
            if x < 10 {
                if at < out.len() as u64 {
                    out[at as usize] = 48u8.wrapping_add(x as u8);
                }
                return at.wrapping_add(1);
            }
            let pair: u64 = x << 1u64;
            if at < out.len() as u64 {
                out[at as usize] = rt::DEC_PAIRS[pair as usize];
                let next: u64 = at.wrapping_add(1);
                if next < out.len() as u64 {
                    out[next as usize] = rt::DEC_PAIRS[pair.wrapping_add(1) as usize];
                }
            }
            return at.wrapping_add(2);
        }
        return rt::write_decimal_mid_small(out, at, x);
    }
    rt::write_decimal_mid_big(out, at, x)
}

// std/text/fmt.blood
/// Writes `x` in decimal with a leading `-` when it is negative, the most negative i64 exact.
#[inline]
pub fn write_i64(out: &mut [u8], at: u64, x: i64) -> u64 {
    if x < 0 {
        let mag: u64 = rt::i64_::unsigned_abs(x);
        if at < out.len() as u64 {
            out[at as usize] = 45;
            rt::text::write_decimal(out, at.wrapping_add(1), mag)
        } else {
            at.wrapping_add(1).wrapping_add(rt::text::decimal_len(mag))
        }
    } else {
        rt::text::write_decimal(out, at, x as u64)
    }
}

/// `std.text.Ascii`.
#[inline]
pub const fn Ascii(v: u8) -> u8 {
    assert!(v < 128, "std.text.Ascii");
    v
}

// std/text/fmt.blood
/// Appends `x` wrapped in double quotes, escaping `\`, `"`, `\n`, `\r`, `\t`, `\0`, and any other
/// ASCII control byte (`0x00..=0x1f`, `0x7f`) as lowercase `\xHH`. Printable ASCII and valid UTF-8
/// bytes `>= 0x80` pass through verbatim in contiguous runs with no temporary heap allocations.
#[cfg(test)]
pub fn push_quoted(s: &mut Str, x: &str) {
    let n: u64 = x.len() as u64;
    if n <= 21 {
        let bs = x.as_bytes();
        let first: u64 = rt::find_quote_escape_small(bs, n);
        if first == n {
            if n == 0 {
                s.push_str("\"\"");
                return;
            }
            let mut tmp: [u8; 24] = [34u8; 24];
            rt::copy_bytes_range(&mut tmp, 1, bs, 0, n);
            s.push_str(rt::raw_str_view(&tmp[..n.wrapping_add(2) as usize]));
            return;
        }
        let mut tmp: [u8; 96] = [0u8; 96];
        let w: u64 = rt::quote_small_escaped(bs, n, first, &mut tmp);
        let mut at: u64 = 0;
        while w.wrapping_sub(at) > 23 {
            let mut end: u64 = at.wrapping_add(23);
            while (tmp[end as usize] & 0xc0) == 0x80 {
                end = end.wrapping_sub(1);
            }
            s.push_str(rt::raw_str_view(&tmp[at as usize..end as usize]));
            at = end;
        }
        s.push_str(rt::raw_str_view(&tmp[at as usize..w as usize]));
        return;
    }
    rt::write_quoted::<Str>(s, x);
}
