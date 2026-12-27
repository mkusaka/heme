//! Translated from `std.text_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_repeated_string(random: &mut Tape) {
    let n = random.pick(10);
    let s = rt::text::repeat("a", n);
    assert_eq!(s.len() as u64, n);
    let count = 24 + random.pick(128);
    let mut out = Str::with_capacity(count as usize);
    out.push_str(&rt::text::repeat("a", count));
    rt::text_reserve(&mut out, n);
    out.push_str(&s);
    let tail = random.pick(10);
    assert_eq!(random.at, 3);
    out.push_str(&rt::text::repeat("a", tail));
    assert_eq!(&*out, &*rt::text::repeat("a", count + n + tail));
}

// std/text_tests.blood
#[cfg(test)]
/// The same bytes as `v`, in a buffer of its own.
#[cfg(test)]
pub fn copy_of(v: &Vec<u8>) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(v.len());
    for i in 0..v.len() as u64 {
        out.push(v[i as usize]);
    }
    out
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_u64_malformed_at(s: &str) -> i64 {
    match 'try_1: {
        let _: u64 = match rt::num::parse_u64(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(-1)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { at })) => at as i64,
        Err(rt::OneOf2::B(Overflow {})) => -2,
    }
}

// std/text_tests.blood
#[cfg(test)]
/// The three trim views of `s` against the owned forms, each view passed straight into
/// [[text_eq]]: a view never lands in a local.
#[cfg(test)]
pub(crate) fn trim_views_match(s: &str, want0: &str, want1: &str, want2: &str) -> bool {
    rt::text_tests::text_eq(rt::text::trim_view(s), want0)
        && rt::text_tests::text_eq(rt::text::trim_start_view(s), want1)
        && rt::text_tests::text_eq(rt::text::trim_end_view(s), want2)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn text_len(s: &str) -> u64 {
    s.len() as u64
}

// std/text_tests.blood
#[cfg(test)]
/// The owned text of a view. A view-returning call passes straight into another function's
/// view parameter; binding one to a local waits on b1883, so tests consume them here.
#[cfg(test)]
pub(crate) fn text_of(s: &str) -> Str {
    rt::owned(&s)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn trim_views_match_zero_alloc(sample: &str, t0: &str, t1: &str, t2: &str) -> bool {
    let _budget = AllocBudget::new(0);
    rt::text_tests::trim_views_match(sample, t0, t1, t2)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn replace_miss_at_most_one_alloc(rep: &str) -> Str {
    let _budget = AllocBudget::new(1);
    rt::text::replace(rep, "zzzz", "y")
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn join_at_most_one_alloc(parts: &Vec<Str>, sep: &str) -> Str {
    let _budget = AllocBudget::new(1);
    rt::text::join(parts, sep)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn join_zero_alloc(parts: &Vec<Str>, sep: &str) -> Str {
    let _budget = AllocBudget::new(0);
    rt::text::join(parts, sep)
}

// std/text_tests.blood
#[cfg(test)]
/// A warmed 128-byte build cleared and rebuilt sixteen times. The block and its capacity are both
/// already there, so any allocation inside `clear` or `push` traps this function.
#[cfg(test)]
pub(crate) fn clear_and_refill(s: &mut Str) {
    let _budget = AllocBudget::new(0);
    for _i in 0u64..16 {
        s.clear();
        for _j in 0u64..8 {
            s.push_str("fedcba9876543210");
        }
    }
}

#[cfg(test)]
#[cfg(test)]
pub use rt::text_more::str_parts;

// std/text_tests.blood
#[cfg(test)]
/// `s.lines()` and `s.lines_views()` hold the same lines, byte for byte.
#[cfg(test)]
pub(crate) fn lines_views_match(s: &str) -> bool {
    let owned: Vec<Str> = rt::text::lines(s);
    let views = rt::text::lines_views(s);
    if owned.len() != views.len() {
        return false;
    }
    let mut same: bool = true;
    for i in 0..owned.len() as u64 {
        if owned[i as usize] != *views[i as usize] {
            same = false;
            break;
        }
    }
    same
}

// std/text_tests.blood
#[cfg(test)]
/// `s.split(sep)` and `s.split_views(sep)` hold the same parts, byte for byte. `sep` moves
/// because `split_views` gives its separator up, so the parts it lends borrow `s` alone.
#[cfg(test)]
pub(crate) fn split_views_match(s: &str, sep: Str) -> bool {
    let owned: Vec<Str> = rt::text::split(s, &sep);
    let views = rt::text::split_views(s, sep);
    if owned.len() != views.len() {
        return false;
    }
    let mut same: bool = true;
    for i in 0..owned.len() as u64 {
        if owned[i as usize] != *views[i as usize] {
            same = false;
            break;
        }
    }
    same
}

// std/text_tests.blood
#[cfg(test)]
/// `Less`, `Equal` and `Greater` as 0, 1 and 2, so two orderings compare as words.
#[cfg(test)]
pub(crate) fn order_rank(o: Ordering) -> u64 {
    match o {
        Ordering::Less => 0,
        Ordering::Equal => 1,
        Ordering::Greater => 2,
    }
}

// std/text_tests.blood
#[cfg(test)]
/// The order every word step must match: one byte at a time, the shorter key first when one is
/// a prefix of the other.
#[cfg(test)]
pub(crate) fn ref_cmp(a: &str, b: &str) -> Ordering {
    let n: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    let at: u64 = {
        let mut i: u64 = 0;
        loop {
            if i == n {
                break n;
            } else if a.as_bytes()[i as usize] == b.as_bytes()[i as usize] {
                {
                    i = i + 1;
                    continue;
                };
            } else {
                break i;
            }
        }
    };
    if at < n {
        if a.as_bytes()[at as usize] < b.as_bytes()[at as usize] {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    } else if a.len() < b.len() {
        Ordering::Less
    } else if a.len() > b.len() {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

// std/text_tests.blood
#[cfg(test)]
/// Byte-by-byte oracle for `n` copies of `part` separated by `sep`.
#[cfg(test)]
pub(crate) fn join_pattern_matches(part: &str, n: u64, sep: &str, got: &str) -> bool {
    let sl: u64 = sep.len() as u64;
    let pl: u64 = part.len() as u64;
    let total: u64 = n * pl + (if n > 0 { (n - 1) * sl } else { 0 });
    if got.len() as u64 != total {
        return false;
    }
    let mut at: u64 = 0;
    let mut ok: bool = true;
    for i in 0..n {
        if i > 0 {
            for k in 0..sl {
                if got.as_bytes()[at as usize] != sep.as_bytes()[k as usize] {
                    ok = false;
                }
                at = at + 1;
            }
        }
        for k in 0..pl {
            if got.as_bytes()[at as usize] != part.as_bytes()[k as usize] {
                ok = false;
            }
            at = at + 1;
        }
    }
    ok && at == total
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SPLIT_JOIN_CONST: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text::join(&rt::text::split("a,b,c", ","), "|"));

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SPLIT_JOIN_CONST_MULTI: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text::join(&rt::text::split("alpha,beta,gamma", ","), " :: "));

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SPLIT_JOIN_CONST_TAIL: std::sync::LazyLock<Str> = std::sync::LazyLock::new(|| {
    rt::text::join(
        &vec![
            Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            Str::lit("12345"),
        ],
        ", ",
    )
});

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn pattern_len_text(len: u64) -> Str {
    let mut out: Str = Str::new();
    let mut i: u64 = 0;
    while i < len {
        rt::text::push_byte(&mut out, (97 + (i % 26)) as u8);
        i = i + 1;
    }
    out
}

// std/text_tests.blood
#[cfg(test)]
/// Builds a base prefix + comma + suffix string for split edge checks.
#[cfg(test)]
pub(crate) fn split_pair_matches(base: &str, cut: u64) -> bool {
    let want0: Str = Str::from(&base[..cut as usize]);
    let want1: Str = Str::from(&base[cut as usize..base.len()]);
    let mut s: Str = Str::new();
    s.push_str(&want0);
    s.push_str(",");
    s.push_str(&want1);
    let parts: Vec<Str> = rt::text::split(&s, ",");
    parts.len() == 2 && parts[0] == want0 && parts[1] == want1
}

// std/text_tests.blood
#[cfg(test)]
/// Byte-scan oracle for split: the same parts the scalar separator loop would produce.
#[cfg(test)]
pub(crate) fn split_scan_oracle(s: &str, sep: &str) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    if sep.is_empty() {
        out.push(rt::owned(&s));
        return out;
    }
    let n: u64 = s.len() as u64;
    let mut start: u64 = 0;
    let mut at: u64 = 0;
    loop {
        let hit: u64 = rt::text::find_sub_in(s, at, n, sep).unwrap_or(n);
        out.push(Str::from(&s[start as usize..hit as usize]));
        if hit == n {
            break;
        }
        start = hit + sep.len() as u64;
        at = hit + sep.len() as u64;
    }
    out
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn count_pair_no_alloc(s: &str, needle: &str) -> u64 {
    let _budget = AllocBudget::new(0);
    rt::text::count(s, needle)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn req_text_laws(p: &str, f: &str, y: &str, s: &str) -> u64 {
    assert!(
        p.starts_with("/")
            && f.ends_with(".blood")
            && y.eq_ignore_ascii_case("yes_long_word")
            && rt::text::char_count(s) <= 8
    );
    rt::text::char_count(s)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static PUSH_BYTE_ALL_ASCII_CONST: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text_tests::push_byte_all_ascii());

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static PUSH_INT_BOUNDARIES_CONST: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text_tests::push_int_boundaries_transcript());

// std/text_tests.blood
#[cfg(test)]
/// Builds a deterministic transcript covering `push_u64` and `push_i64` across `0`, `1..=100`,
/// `999..=1001`, every `10^k - 1`, `10^k`, `10^k + 1` (`k = 1..=19` for `u64`, `k = 1..=18` for
/// signed negative), `u64.MAX`, `i64.MIN`, and `i64.MAX` on empty and non-empty targets so BIR VM
/// `const` evaluation and native `-O3` execution can be compared verbatim.
#[cfg(test)]
pub(crate) fn push_int_boundaries_transcript() -> Str {
    let mut out: Str = Str::new();
    for n in 0u64..101 {
        let mut e: Str = Str::new();
        rt::text::push_u64(&mut e, n);
        out.push_str(&e);
        rt::text::push_byte(&mut out, b',');
        rt::text::push_u64(&mut out, n);
        rt::text::push_byte(&mut out, b';');
    }
    for n in 999u64..1002 {
        let mut e: Str = Str::new();
        rt::text::push_u64(&mut e, n);
        out.push_str(&e);
        rt::text::push_byte(&mut out, b',');
    }
    let mut p: u64 = 10;
    for k in 1u64..20 {
        let mut a: Str = Str::new();
        rt::text::push_u64(&mut a, p - 1);
        let mut b: Str = Str::new();
        rt::text::push_u64(&mut b, p);
        let mut c: Str = Str::new();
        rt::text::push_u64(&mut c, p + 1);
        out.push_str(&a);
        rt::text::push_byte(&mut out, b',');
        out.push_str(&b);
        rt::text::push_byte(&mut out, b',');
        out.push_str(&c);
        rt::text::push_byte(&mut out, b',');
        rt::text::push_u64(&mut out, p - 1);
        rt::text::push_byte(&mut out, b',');
        rt::text::push_u64(&mut out, p);
        rt::text::push_byte(&mut out, b',');
        rt::text::push_u64(&mut out, p + 1);
        rt::text::push_byte(&mut out, b';');
        if k <= 18 {
            let neg_lo: i64 = 0 - (p - 1) as i64;
            let neg_eq: i64 = 0 - p as i64;
            let neg_hi: i64 = 0 - (p + 1) as i64;
            let mut na: Str = Str::new();
            rt::text::push_i64(&mut na, neg_lo);
            let mut nb: Str = Str::new();
            rt::text::push_i64(&mut nb, neg_eq);
            let mut nc: Str = Str::new();
            rt::text::push_i64(&mut nc, neg_hi);
            out.push_str(&na);
            rt::text::push_byte(&mut out, b',');
            out.push_str(&nb);
            rt::text::push_byte(&mut out, b',');
            out.push_str(&nc);
            rt::text::push_byte(&mut out, b',');
            rt::text::push_i64(&mut out, neg_lo);
            rt::text::push_byte(&mut out, b',');
            rt::text::push_i64(&mut out, neg_eq);
            rt::text::push_byte(&mut out, b',');
            rt::text::push_i64(&mut out, neg_hi);
            rt::text::push_byte(&mut out, b';');
        }
        if k < 19 {
            p = p * 10;
        }
    }
    let mut umax: Str = Str::new();
    rt::text::push_u64(&mut umax, 18446744073709551615);
    let imin_val: i64 = 0 - 9223372036854775807 - 1;
    let mut imin: Str = Str::new();
    rt::text::push_i64(&mut imin, imin_val);
    let mut imax: Str = Str::new();
    rt::text::push_i64(&mut imax, 9223372036854775807);
    out.push_str(&umax);
    rt::text::push_byte(&mut out, b',');
    out.push_str(&imin);
    rt::text::push_byte(&mut out, b',');
    out.push_str(&imax);
    rt::text::push_byte(&mut out, b',');
    rt::text::push_u64(&mut out, 18446744073709551615);
    rt::text::push_byte(&mut out, b',');
    rt::text::push_i64(&mut out, imin_val);
    rt::text::push_byte(&mut out, b',');
    rt::text::push_i64(&mut out, 9223372036854775807);
    out
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CMP_VM_CHECK: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    matches!(rt::text::cmp("", ""), Ordering::Equal)
        && matches!(rt::text::cmp("", "a"), Ordering::Less)
        && matches!(rt::text::cmp("pre", "post"), Ordering::Greater)
        && matches!(rt::text::cmp("abcd", "abce"), Ordering::Less)
        && matches!(rt::text::cmp("abcdefg", "abcdeff"), Ordering::Greater)
        && matches!(rt::text::cmp("01234567", "01234567"), Ordering::Equal)
        && matches!(rt::text::cmp("key_1000001", "key_1000002"), Ordering::Less)
        && matches!(
            rt::text::cmp("0123456789abcdef", "0123456789abcdeg"),
            Ordering::Less
        )
        && matches!(
            rt::text::cmp("0123456789abcdef0", "0123456789abcdef1"),
            Ordering::Less
        )
        && matches!(
            rt::text::cmp("0123456789abcdef0123456", "0123456789abcdef01234567"),
            Ordering::Less
        )
        && matches!(
            rt::text::cmp(
                "0123456789abcdef0123456789abcdefa",
                "0123456789abcdef0123456789abcdefb"
            ),
            Ordering::Less
        )
});

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn cmp_under_zero_heap(a: &str, b: &str) -> Ordering {
    let _budget = AllocBudget::new(0);
    rt::text::cmp(a, b)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_push_u64_i64_range_zero_alloc() -> (u64, i64) {
    let _budget = AllocBudget::new(0);
    for n in 0u64..1000 {
        let mut s: Str = Str::new();
        rt::text::push_u64(&mut s, n);
        let mut pre: Str = Str::lit("p=");
        rt::text::push_u64(&mut pre, n);
        assert!(s.len() as u64 == rt::text::decimal_len(n) && pre == rt::str_concat("p=", &s));
        assert_eq!(
            (match rt::num::parse_u64(&s) {
                Ok(v) => v,
                Err(rt::OneOf2::A(Malformed { .. })) => 9999,
                Err(rt::OneOf2::B(Overflow {})) => 9999,
            }),
            n
        );
        if n > 0 {
            let mut neg: Str = Str::new();
            rt::text::push_i64(&mut neg, 0 - n as i64);
            let mut npre: Str = Str::lit("p=");
            rt::text::push_i64(&mut npre, 0 - n as i64);
            assert!(neg == rt::str_concat("-", &s) && npre == rt::str_concat("p=-", &s));
        }
    }
    let prefixes: [Str; 4] = [Str::new(), Str::lit("a"), Str::lit("ab"), Str::lit("abc")];
    let umax: u64 = 18446744073709551615;
    let imin: i64 = 0 - 9223372036854775807 - 1;
    for i in 0u64..4 {
        let pfx = &prefixes[i as usize];
        let mut su: Str = Str::new();
        su.push_str(pfx);
        rt::text::push_u64(&mut su, umax);
        assert!(
            su.len() as u64 == 20 + i
                && su == rt::str_concat(&prefixes[i as usize], "18446744073709551615")
        );
        let mut si: Str = Str::new();
        si.push_str(pfx);
        rt::text::push_i64(&mut si, imin);
        assert!(
            si.len() as u64 == 20 + i
                && si == rt::str_concat(&prefixes[i as usize], "-9223372036854775808")
        );
    }
    (umax, imin)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn refill_preallocated_numbers(s: &mut Str, u_cases: &[u64], i_cases: &[i64]) {
    let _budget = AllocBudget::new(0);
    for i in 0u64..u_cases.len() as u64 {
        s.clear();
        rt::text::push_u64(s, u_cases[i as usize]);
        s.push_str(":trailing-bytes-past-sso-24");
    }
    for i in 0u64..i_cases.len() as u64 {
        s.clear();
        rt::text::push_i64(s, i_cases[i as usize]);
        s.push_str(":trailing-bytes-past-sso-24");
    }
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn lossy_of(raw: &Vec<u8>) -> Str {
    rt::text::from_utf8_lossy(raw)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn utf8_slice_err_at(raw: &Vec<u8>) -> u64 {
    match 'try_1: {
        let _ = match bytes_to_str(raw) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(999999)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => at,
    }
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn utf8_slice_ok(raw: &Vec<u8>) -> Result<Str, Malformed> {
    bytes_to_str(raw)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_hostile_utf8_at(
    prefix_len: u64,
    bad: &[u8],
    rel_err: u64,
    reps: u64,
    suffix: &str,
) -> bool {
    let mut raw: Bytes =
        Bytes::with_capacity((prefix_len + bad.len() as u64 + suffix.len() as u64) as usize);
    for _i in 0..prefix_len {
        rt::push_byte(&mut raw, b'a');
    }
    rt::push_bytes(&mut raw, bad);
    rt::push_bytes(&mut raw, suffix.as_bytes());
    let mut want_lossy: Str = rt::text::repeat("a", prefix_len);
    for _r in 0..reps {
        want_lossy.push_str("\u{FFFD}");
    }
    want_lossy.push_str(suffix);
    let slice_err: u64 = match 'try_3: {
        let _ = match bytes_to_str(&raw) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(999999)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => at,
    };
    slice_err == prefix_len + rel_err && rt::text::from_utf8_lossy(&raw) == want_lossy
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const EMPTY_LITERAL: bool = "".is_empty();

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const FIELD_OF_LITERAL: u64 = "abc".len() as u64;

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const LEN_OF_LITERAL: u64 = "abc".len() as u64;

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static PUSH_HELPERS_CONST: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text_tests::push_helpers_const_sample());

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_helpers_const_sample() -> Str {
    let mut s: Str = Str::new();
    rt::text::push_scalar(&mut s, 65);
    rt::text::push_scalar(&mut s, 0xE9);
    rt::text::push_scalar(&mut s, 0x20AC);
    rt::text::push_scalar(&mut s, 0x1F600);
    rt::text::push_scalar(&mut s, 0xD800);
    rt::text::push_scalar(&mut s, 0x110000);
    rt::text::push_byte(&mut s, b':');
    rt::text::push_bool(&mut s, true);
    rt::text::push_byte(&mut s, b',');
    rt::text::push_bool(&mut s, false);
    match rt::text::push_utf8(&mut s, b":ok") {
        Ok(()) => {}
        Err(Malformed { .. }) => s.push_str(":err"),
    };
    s
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn clamp_opt_u64(d: Option<u64>, cap: u64) -> Option<u64> {
    match d {
        Some(v) => {
            if v <= cap {
                Some(v)
            } else {
                None
            }
        }
        None => None,
    }
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn opt_u64_eq(a: Option<u64>, b: Option<u64>) -> bool {
    match a {
        Some(x) => match b {
            Some(y) => x == y,
            None => false,
        },
        None => match b {
            Some(_) => false,
            None => true,
        },
    }
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_damerau_cap01_zero_alloc(
    base: &str,
    same: &str,
    sub_s: &str,
    sub_m: &str,
    sub_e: &str,
    swap_s: &str,
    swap_m: &str,
    swap_e: &str,
    ins_s: &str,
    ins_m: &str,
    ins_e: &str,
    del_s: &str,
    del_m: &str,
    del_e: &str,
    d2_sub: &str,
    d2_swap: &str,
    d2_len: &str,
) -> bool {
    let _budget = AllocBudget::new(0);
    let ok0: bool =
        rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, same, 0), Some(0))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, sub_s, 0), None)
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, sub_m, 0), None)
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, sub_e, 0), None)
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, swap_m, 0), None)
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, ins_m, 0), None)
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, del_m, 0), None);
    let ok1: bool =
        rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, same, 1), Some(0))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, sub_s, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, sub_m, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, sub_e, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, swap_s, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, swap_m, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, swap_e, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, ins_s, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, ins_m, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, ins_e, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, del_s, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, del_m, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, del_e, 1), Some(1))
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, d2_sub, 1), None)
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, d2_swap, 1), None)
            && rt::text_tests::opt_u64_eq(rt::text::damerau_levenshtein(base, d2_len, 1), None);
    ok0 && ok1
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_pattern_str(len: u64) -> Str {
    let mut s: Str = Str::with_capacity(len as usize);
    for i in 0u64..len {
        let ch: u8 = 97 + (i % 4) as u8;
        rt::text::push_byte(&mut s, ch);
    }
    s
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn with_byte_deleted(src: &str, at: u64) -> Str {
    let mut out: Str = Str::with_capacity(src.len() - 1);
    out.push_str(&src[..at as usize]);
    out.push_str(&src[(at + 1) as usize..src.len()]);
    out
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn with_byte_inserted(src: &str, at: u64, ch: &str) -> Str {
    let mut out: Str = Str::with_capacity(src.len() + ch.len());
    out.push_str(&src[..at as usize]);
    out.push_str(ch);
    out.push_str(&src[at as usize..src.len()]);
    out
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn with_byte_replaced(src: &str, at: u64, ch: &str) -> Str {
    let mut out: Str = Str::with_capacity(src.len());
    out.push_str(&src[..at as usize]);
    out.push_str(ch);
    out.push_str(&src[(at + 1) as usize..src.len()]);
    out
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn with_bytes_swapped(src: &str, i0: u64, i1: u64) -> Str {
    let mut out: Str = Str::with_capacity(src.len());
    out.push_str(&src[..i0 as usize]);
    out.push_str(&src[i1 as usize..(i1 + 1) as usize]);
    out.push_str(&src[(i0 + 1) as usize..i1 as usize]);
    out.push_str(&src[i0 as usize..(i0 + 1) as usize]);
    out.push_str(&src[(i1 + 1) as usize..src.len()]);
    out
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn replace_repeat_inline_lens_zero_alloc() -> (u64, u64, u64, u64, u64, u64, u64) {
    let _budget = AllocBudget::new(0);
    let r1: Str = rt::text::replace("0123456789/123456789/12", "/", "-");
    let r2: Str = rt::text::replace_ascii_byte("日本語/CAFÉ", 47, 95);
    let r3: Str = rt::text::replace("0123456789/123456789/12", "/", "");
    let r4: Str = rt::text::repeat(" ", 23);
    let r5: Str = rt::text::repeat("abc", 7);
    let r6: Str = rt::text::repeat("abcdefgh", 2);
    let r7: Str = rt::text::replace("///", "/", "");
    (
        r1.len() as u64,
        r2.len() as u64,
        r3.len() as u64,
        r4.len() as u64,
        r5.len() as u64,
        r6.len() as u64,
        r7.len() as u64,
    )
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn replace_sso_stack_zero_alloc(
    s1: &str,
    s2: &str,
    s3: &str,
    s4: &str,
) -> (Str, Str, Str, Str) {
    let _budget = AllocBudget::new(0);
    let r1: Str = rt::text::replace(s1, "/", "::");
    let r2: Str = rt::text::replace(s2, "abc", "xyz");
    let r3: Str = rt::text::replace(s3, "foo", "x");
    let r4: Str = rt::text::replace(s4, "ab", "xyz");
    (r1, r2, r3, r4)
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static WIN1252_CONST_ASCII: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text::from_windows_1252(b"hello world"));

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static WIN1252_CONST_EMPTY: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text::from_windows_1252(&[]));

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static WIN1252_CONST_EURO: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| rt::text::windows_1252_char(0x80));

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static WIN1252_CONST_LONG: std::sync::LazyLock<Str> = std::sync::LazyLock::new(|| {
    rt::text::from_windows_1252(&[
        0x50, 0x72, 0x69, 0x63, 0x65, 0x3A, 0x20, 0x80, 0x31, 0x32, 0x2E, 0x35, 0x30, 0x20, 0x97,
        0x20, 0x93, 0x63, 0x61, 0x66, 0xE9, 0x94, 0x20, 0x72, 0xE9, 0x73, 0x75, 0x6D, 0xE9, 0x99,
        0x20, 0x95, 0x20, 0x6E, 0x61, 0xEF, 0x76, 0x65,
    ])
});

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static WIN1252_CONST_MIXED: std::sync::LazyLock<Str> = std::sync::LazyLock::new(|| {
    rt::text::from_windows_1252(&[
        0x63, 0x61, 0x66, 0xE9, 0x20, 0x97, 0x20, 0x80, 0x31, 0x30, 0x99,
    ])
});

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static WIN1252_CONST_PUSH: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text_tests::win1252_const_push_demo());

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static WIN1252_CONST_UNASSIGNED: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| rt::text::windows_1252_char(0x81));

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn text_eq(a: &str, b: &str) -> bool {
    a == b
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_byte_all_ascii() -> Str {
    let mut s: Str = Str::new();
    for i in 0u64..128 {
        rt::text::push_byte(&mut s, i as u8);
    }
    s
}

// std/text_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn win1252_const_push_demo() -> Str {
    let mut s: Str = Str::lit("x:");
    rt::text::push_windows_1252(&mut s, &[0x80, 0x35]);
    rt::text::push_windows_1252(&mut s, &[]);
    rt::text::push_windows_1252(&mut s, &[0x20, 0xE9]);
    s
}
