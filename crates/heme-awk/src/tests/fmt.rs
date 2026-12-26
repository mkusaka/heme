//! Port of `fmt_tests.blood`: `printf` formats and the cache of compiled ones.

use std::rc::Weak;

use super::*;
use crate::lru;
use crate::tests::*;

fn ft_render_enc(fmt: &str, args: &[Arg], convfmt: &str, utf8: bool) -> Res<Vec<u8>> {
    let plan = compile(fmt.as_bytes())?;
    let mut out = vec![];
    let env = Env {
        convfmt: convfmt.as_bytes(),
        utf8,
    };
    render(&mut out, &plan, args, env)?;
    Ok(out)
}

fn ft_render(fmt: &str, args: &[Arg], utf8: bool) -> Res<Vec<u8>> {
    ft_render_enc(fmt, args, "%.6g", utf8)
}

fn int(x: i64) -> Arg<'static> {
    Arg::Num(x as f64)
}

/// A value that was never assigned is passed as empty text.
const UNINIT: Arg = Arg::Str(b"");

/// `x` under a format without `*`. A negative `prec` stands for none.
fn ft_float_expected(x: f64, conv: char, flags: &str, width: usize, prec: i32) -> Vec<u8> {
    let width = if width == 0 {
        String::new()
    } else {
        width.to_string()
    };
    let prec = if prec < 0 {
        String::new()
    } else {
        format!(".{prec}")
    };
    ft_render(
        &format!("%{flags}{width}{prec}{conv}"),
        &[Arg::Num(x)],
        UTF8,
    )
    .unwrap()
}

fn ft_compile_fails(fmt: &str) -> bool {
    compile(fmt.as_bytes()).is_err()
}

fn ft_compile_err_msg(fmt: &str) -> &'static str {
    compile(fmt.as_bytes()).expect_err("bad format")
}

fn ft_render_fails(fmt: &str, args: &[Arg]) -> bool {
    ft_render(fmt, args, UTF8).is_err()
}

/// Blood's `format_float_spec_into`: `flags` as in `Spec`, a negative `width` adjusts to the
/// left and a negative `prec` is none.
pub fn format_spec(x: f64, conv: u8, flags: u8, width: i32, prec: i32, utf8: bool) -> Vec<u8> {
    let mut out = vec![];
    let spec = Spec {
        conv,
        flags: if width < 0 { flags | LEFT } else { flags },
        width: Dim::None,
        prec: Dim::None,
    };
    let width = width.unsigned_abs() as usize;
    emit_num(&mut out, x, spec, width, usize::try_from(prec).ok(), utf8);
    out
}

pub fn format_spec_into(out: &mut Vec<u8>, x: f64, conv: u8, prec: usize) {
    let spec = Spec {
        conv,
        flags: 0,
        width: Dim::None,
        prec: Dim::None,
    };
    emit_num(out, x, spec, 0, Some(prec), SINGLE);
}

/// The sign for a number that is negative, or under the flags `+` and blank.
pub fn sign_byte(neg: bool, plus: bool, space: bool) -> u8 {
    let flags = if plus { PLUS } else { 0 } | if space { SPACE } else { 0 };
    sign(neg, flags).first().copied().unwrap_or(0)
}

fn make_numbered_fmt(k: usize) -> Vec<u8> {
    format!("k{k}=%d").into_bytes()
}

/// Bytes that take up to `max` characters, and how many those are.
fn utf_prefix_and_count(s: &[u8], limited: bool, max: usize, utf8: bool) -> (usize, usize) {
    let n = if limited {
        utf::char_offset(s, max, utf8)
    } else {
        s.len()
    };
    (n, utf::char_len(&s[..n], utf8))
}

#[test]
fn fmt_percent_literals_and_length_modifiers_compile_and_render() {
    let p_empty = compile(b"").unwrap();
    assert!(p_empty.parts.is_empty() && p_empty.args.is_empty());

    let o_pct = ft_render("%%|%5%|a%%b", &[], UTF8).unwrap();
    assert!(eq(&o_pct[..], "%|%|a%b"));

    let o_pct_star = ft_render("[%*%][%d]", &[int(5), int(7)], UTF8).unwrap();
    assert!(eq(&o_pct_star[..], "[%][7]"));

    let o_mods = ft_render(
        "%hd|%hhd|%ld|%lld|%jd|%zd|%td|%ji|%'d",
        &[
            int(1),
            int(2),
            int(3),
            int(4),
            int(5),
            int(6),
            int(7),
            int(-8),
            int(1234),
        ],
        UTF8,
    )
    .unwrap();
    assert!(eq(&o_mods[..], "1|2|3|4|5|6|7|-8|1234"));

    // `%Lf` and all float conversions compile cleanly.
    let p_lf = compile(b"%Lf %f %F %e %E %g %G %a %A").unwrap();
    assert!(p_lf.args.len() == 9);

    // Extra args beyond `plan.arg_count` are ignored.
    let o_extra = ft_render("%d", &[int(9), int(10)], UTF8).unwrap();
    assert!(eq(&o_extra[..], "9"));
}

#[test]
fn fmt_decimal_integers_cover_1d_08d_signs_precision_i64_bounds_and_1e19() {
    let vals = [
        int(0),
        int(7),
        int(-7),
        int(42),
        int(i64::MIN),
        int(i64::MAX),
    ];
    for v in vals {
        let a = ft_render("%d", &[v], UTF8).unwrap();
        let b = ft_render("%1d", &[v], UTF8).unwrap();
        assert!(eq(&a[..], &b[..]));
    }

    let o_pad = ft_render(
        "[%08d][%08d][%+08d][% 08d][%-08d][%08.3d][%+ d]",
        &[
            int(42),
            int(-42),
            int(42),
            int(42),
            int(42),
            int(42),
            int(3),
        ],
        UTF8,
    )
    .unwrap();
    assert!(eq(
        &o_pad[..],
        "[00000042][-0000042][+0000042][ 0000042][42      ][     042][+3]"
    ));

    let o_zero_prec = ft_render(
        "[%.0d][%.d][%+.0d][%5.0d][%05.0d]",
        &[int(0), int(0), int(0), int(0), int(0)],
        UTF8,
    )
    .unwrap();
    assert!(eq(&o_zero_prec[..], "[][][+][     ][     ]"));

    // Large floats in `[2^63, 2^64)` and signed boundaries plus truncation and `-0.0`.
    let o_1e19 = ft_render("%d", &[Arg::Num(1e19)], UTF8).unwrap();
    assert!(eq(&o_1e19[..], "10000000000000000000"));

    let o_2p63 = ft_render(
        "%d|%d|%d|%d|%d|%d",
        &[
            Arg::Num(9223372036854775808.0),
            Arg::Num(-9223372036854775808.0),
            Arg::Num(-0.0),
            Arg::Num(3.9),
            Arg::Num(-3.9),
            UNINIT,
        ],
        UTF8,
    )
    .unwrap();
    assert!(eq(
        &o_2p63[..],
        "9223372036854775808|-9223372036854775808|0|3|-3|0"
    ));

    // Non-finite floats format as `0` in `%d` (matching `bawk` v1 regression suite).
    let o_nf = ft_render(
        "%d|%d|%d",
        &[
            Arg::Num(1.0 / 0.0),
            Arg::Num(-1.0 / 0.0),
            Arg::Num(f64::NAN),
        ],
        UTF8,
    )
    .unwrap();
    assert!(eq(&o_nf[..], "0|0|0"));

    // Huge `%d` (`>= 2^64` / `< -2^63`) delegates digits to `format_float_spec_into(FixLo, 0)`.
    let o_huge = ft_render("%d", &[Arg::Num(1e20)], UTF8).unwrap();
    let exp_huge = ft_float_expected(1e20, 'f', "", 0, 0);
    assert!(eq(&o_huge[..], &exp_huge[..]));

    let o_neg_huge = ft_render("%d", &[Arg::Num(-1e20)], UTF8).unwrap();
    let mut exp_neg_huge = Vec::<u8>::new();
    exp_neg_huge.push(b'-');
    exp_neg_huge.push_bytes(&exp_huge[..]);
    assert!(eq(&o_neg_huge[..], &exp_neg_huge[..]));

    // String prefix coercion and dynamic star width/precision on `%d`.
    let s42 = b"  42abc";
    let sbad = b"xyz";
    let o_str_d = ft_render_enc(
        "%d|%d|[%*.*d][%*.*d][%0*d]",
        &[
            Arg::Str(s42),
            Arg::Str(sbad),
            int(-5),
            int(-1),
            int(42),
            int(6),
            int(3),
            int(42),
            int(-5),
            int(42),
        ],
        "%.6g",
        UTF8,
    )
    .unwrap();
    assert!(eq(&o_str_d[..], "42|0|[42   ][   042][42   ]"));
}

#[test]
fn fmt_unsigned_octal_and_hex_conversions_with_alternate_flags() {
    let o_hex = ft_render(
        "%#x|%#X|%#x|%#.0x|%#06x|%#6.3x",
        &[int(255), int(255), int(0), int(0), int(10), int(10)],
        UTF8,
    )
    .unwrap();
    assert!(eq(&o_hex[..], "0xff|0XFF|0||0x000a| 0x00a"));

    let o_oct = ft_render(
        "%#o|%#.0o|%#.3o|%#o|%#05o|[%#5.3o]",
        &[int(0), int(0), int(0), int(8), int(8), int(8)],
        UTF8,
    )
    .unwrap();
    assert!(eq(&o_oct[..], "0|0|000|010|00010|[  010]"));

    let o_u = ft_render(
        "%u|%x|%o|%u",
        &[int(-1), int(-1), int(-1), Arg::Num(1e19)],
        UTF8,
    )
    .unwrap();
    assert!(eq(
        &o_u[..],
        "18446744073709551615|ffffffffffffffff|1777777777777777777777|10000000000000000000"
    ));
}

#[test]
fn fmt_strings_5s_3s_under_utf_8_single_byte_and_malformed_bytes() {
    let cafe_id = "café".as_bytes();
    let bad_id = b"a\xff\xc3\xa9";

    let o_utf = ft_render_enc(
        "[%5s][%-5s][%.3s][%5.4s][%05s][%.2s][%.-999999999999999999999999s]",
        &[
            Arg::Str(cafe_id),
            Arg::Str(cafe_id),
            Arg::Str(cafe_id),
            Arg::Str(cafe_id),
            Arg::Str(b""),
            Arg::Str(bad_id),
            Arg::Str(cafe_id),
        ],
        "%.6g",
        UTF8,
    )
    .unwrap();
    let exp_utf = Vec::from([
        b'[', b' ', b'c', b'a', b'f', 0xc3u8, 0xa9u8, b']', b'[', b'c', b'a', b'f', 0xc3u8, 0xa9u8,
        b' ', b']', b'[', b'c', b'a', b'f', b']', b'[', b' ', b'c', b'a', b'f', 0xc3u8, 0xa9u8,
        b']', b'[', b' ', b' ', b' ', b' ', b' ', b']', b'[', b'a', 0xffu8, b']', b'[', b'c', b'a',
        b'f', 0xc3u8, 0xa9u8, b']',
    ]);
    assert!(eq(&o_utf[..], &exp_utf[..]));

    // Single-byte mode counts raw bytes (`caf\xc3\xa9` is 5 bytes).
    let o_sb = ft_render_enc(
        "[%5s][%.4s]",
        &[Arg::Str(cafe_id), Arg::Str(cafe_id)],
        "%.6g",
        SINGLE,
    )
    .unwrap();
    let exp_sb = Vec::from([
        b'[', b'c', b'a', b'f', 0xc3u8, 0xa9u8, b']', b'[', b'c', b'a', b'f', 0xc3u8, b']',
    ]);
    assert!(eq(&o_sb[..], &exp_sb[..]));

    // Numeric and uninit arguments with `%s`.
    let o_num = ft_render(
        "[%s][%4s][%.2s][%s]",
        &[int(-12), int(7), int(987), UNINIT],
        UTF8,
    )
    .unwrap();
    assert!(eq(&o_num[..], "[-12][   7][98][]"));

    // Negative dynamic width/prec on `%s`.
    let s_abc = b"abcdef";
    let o_star = ft_render_enc(
        "[%*.*s]",
        &[int(-5), int(-2), Arg::Str(s_abc)],
        "%.6g",
        UTF8,
    )
    .unwrap();
    assert!(eq(&o_star[..], "[abcdef]"));
}

#[test]
fn fmt_c_handles_nul_empty_string_ascii_utf_8_surrogates_and_malformed_bytes() {
    let s_abc = b"abc";
    let s_ea = "é".as_bytes();
    let s_bad = b"\xffz";

    // Core `%c` cases: `0`, `""`, `"abc"`, `233`, `"é"`, `"\xffz"`, `Uninit`, emoji, surrogates, wrap.
    let args = [
        int(0),
        Arg::Str(b""),
        Arg::Str(s_abc),
        int(233),
        Arg::Str(s_ea),
        Arg::Str(s_bad),
        UNINIT,
        int(128512),
        int(55296),
        int(55300),
        int(4294967361),
        int(-1),
    ];
    let o_u = ft_render_enc("%c%c%c%c%c%c%c%c%c%c%c%c", &args, "%.6g", UTF8).unwrap();
    let exp_u = Vec::from([
        0x00u8, 0x00u8, b'a', 0xc3u8, 0xa9u8, 0xc3u8, 0xa9u8, 0xffu8, 0x00u8, 0xf0u8, 0x9fu8,
        0x98u8, 0x80u8, 0x00u8, 0x04u8, 0x41u8, 0xffu8,
    ]);
    assert!(eq(&o_u[..], &exp_u[..]));

    let o_s = ft_render_enc("%c%c%c%c%c%c%c%c%c%c%c%c", &args, "%.6g", SINGLE).unwrap();
    let exp_s = Vec::from([
        0x00u8, 0x00u8, b'a', 0xe9u8, 0xc3u8, 0xffu8, 0x00u8, 0x00u8, 0x00u8, 0x04u8, 0x41u8,
        0xffu8,
    ]);
    assert!(eq(&o_s[..], &exp_s[..]));

    // Width padding and ignored precision on `%c` (including empty string emitting NUL of width 1).
    let o_w = ft_render_enc(
        "[%4c][%-4c][%.0c]",
        &[Arg::Str(s_abc), Arg::Str(b""), Arg::Str(s_abc)],
        "%.6g",
        UTF8,
    )
    .unwrap();
    let exp_w = Vec::from([
        b'[', b' ', b' ', b' ', b'a', b']', b'[', 0x00u8, b' ', b' ', b' ', b']', b'[', b'a', b']',
    ]);
    assert!(eq(&o_w[..], &exp_w[..]));

    // Float truncation and non-finite `%c`.
    let o_f = ft_render(
        "%c%c%c",
        &[Arg::Num(65.9), Arg::Num(f64::NAN), Arg::Num(1.0 / 0.0)],
        UTF8,
    )
    .unwrap();
    assert!(eq(&o_f[..], [b'A', 0x00u8, 0x00u8]));
}

#[test]
fn fmt_floats_delegate_f_and_6f_9007199255_3_to_num_blood() {
    let plan = compile(b"%*.*f").unwrap();
    assert!(plan.args.len() == 3);
    let spec = Spec {
        conv: b'f',
        flags: 0,
        width: Dim::Star,
        prec: Dim::Star,
    };
    assert!(plan.parts == [Part::Spec(spec)]);

    let got_star = ft_render("%*.*f", &[int(8), int(2), Arg::Num(3.5)], UTF8).unwrap();
    let exp_star = ft_float_expected(3.5, 'f', "", 8, 2);
    assert!(eq(&got_star[..], &exp_star[..]));

    let got_big = ft_render("%.6f", &[Arg::Num(9007199255.3)], UTF8).unwrap();
    let exp_big = ft_float_expected(9007199255.3, 'f', "", 0, 6);
    assert!(eq(&got_big[..], &exp_big[..]));

    // Negative dynamic width sets LEFT and clears ZERO; negative dynamic prec passes `-1`.
    let got_neg = ft_render("%+0*.*a", &[int(-10), int(-3), Arg::Num(1.5)], UTF8).unwrap();
    let exp_neg = ft_float_expected(1.5, 'a', "-+", 10, -1);
    assert!(eq(&got_neg[..], &exp_neg[..]));

    assert!(eq(&got_star[..], "    3.50"));
    assert!(eq(&got_big[..], "9007199255.299999"));
}

#[test]
fn fmt_validation_errors_rollback_output_and_respect_width_cap() {
    assert!(ft_compile_fails("%"));
    assert!(ft_compile_fails("abc%05"));
    assert!(ft_compile_fails("%q"));
    assert!(ft_compile_fails("%lllld"));
    assert!(ft_compile_fails("%hjd"));
    assert!(ft_compile_err_msg("%1$d") == "'$' not permitted in awk formats");
    assert!(ft_compile_err_msg("%*$d") == "'$' not permitted in awk formats");
    assert!(ft_compile_err_msg("%.*$d") == "'$' not permitted in awk formats");
    assert!(ft_compile_err_msg("%1000001s") == "printf width or precision exceeds 1000000");
    assert!(ft_compile_err_msg("%.1000001s") == "printf width or precision exceeds 1000000");
    assert!(
        ft_compile_err_msg("%999999999999999999999999s")
            == "printf width or precision exceeds 1000000"
    );

    assert!(ft_render_fails("%d %s", &[int(1)]));
    assert!(ft_render_fails("%*d", &[int(5)]));
    assert!(ft_render_fails("%*s", &[int(1_000_001), UNINIT]));
    assert!(ft_render_fails("%*s", &[int(-1_000_001), UNINIT]));
    assert!(ft_render_fails("%.*s", &[int(1_000_001), UNINIT]));
    assert!(ft_render_fails("%*s", &[Arg::Num(1.0 / 0.0), UNINIT]));
    assert!(ft_render_fails("%*s", &[Arg::Num(-1.0 / 0.0), UNINIT]));
    assert!(ft_render_fails("%.*s", &[Arg::Num(1e19), UNINIT]));
    assert!(ft_render_fails("%*s", &[Arg::Num(1e19), UNINIT]));
    assert!(ft_compile_err_msg("%.1$d") == "'$' not permitted in awk formats");
    // Negative huge precision is omitted cleanly per POSIX.
    let o_neg_inf_p = ft_render("%.*d", &[Arg::Num(-1e19), int(0)], UTF8).unwrap();
    assert!(eq(&o_neg_inf_p[..], "0"));

    // Rollback preserves prior contents of `out` when a later specifier fails.
    let plan = compile(b"prefix %*s").unwrap();
    let mut out = b"keep:".to_vec();
    let env = Env {
        convfmt: b"%.6g",
        utf8: UTF8,
    };
    let failed = render(&mut out, &plan, &[int(1_000_001), UNINIT], env).is_err();
    assert!(failed);
    assert!(eq(&out[..], "keep:"));

    // Exact 1,000,000 width succeeds via chunked `SpareWriter.fill`.
    let big = ft_render("%1000000s", &[UNINIT], UTF8).unwrap();
    assert!(big.len() == 1_000_000 && big[0] == b' ' && big[999_999] == b' ');
}

#[test]
fn fmt_recspan_zero_pin_and_canonical_int_pass_through_edge_cases() {
    let rec0 = "42|-0|007|0|1e19|9007199255.3|café".as_bytes();
    let span = |lo: usize, hi: usize| Arg::Str(&rec0[lo..hi]);
    let args = [
        span(0, 2),   // 42
        span(3, 5),   // -0
        span(6, 9),   // 007
        span(10, 11), // 0
        span(10, 11), // 0
        span(0, 2),   // 42
        span(0, 2),   // 42
        span(12, 16), // 1e19
        span(17, 29), // 9007199255.3
        span(30, 35), // café
    ];
    let out = ft_render("%d|%d|%05d|%.0d|%d|%+d|% d|%s|%.1f|%5s", &args, UTF8).unwrap();
    assert!(eq(&out, "42|0|00007||0|+42| 42|1e19|9007199255.3| café"));
}

#[test]
fn w33fmt_utf_prefix_and_count_inspects_only_the_bounded_prefix_in_utf_8_mode() {
    let s = b"ab\xc3\xa9cd";
    assert!(utf_prefix_and_count(s, true, 0, UTF8) == (0, 0));
    assert!(utf_prefix_and_count(s, true, 1, UTF8) == (1, 1));
    assert!(utf_prefix_and_count(s, true, 2, UTF8) == (2, 2));
    assert!(utf_prefix_and_count(s, true, 3, UTF8) == (4, 3));
    assert!(utf_prefix_and_count(s, true, 10, UTF8) == (6, 5));
    assert!(utf_prefix_and_count(s, false, 0, UTF8) == (6, 5));
    assert!(utf_prefix_and_count(s, true, 3, SINGLE) == (3, 3));
}

/// Blood names cache slots by number and generation and counts pins. Here whoever holds the
/// format keeps it, and a `Weak` shows whether the cache still has it.
#[test]
fn fmtcache_hit_lru_eviction_generation_bump_pinning_and_byte_budget() {
    let mut cache = Cache::new();
    let is_live = |h: &Weak<Plan>| h.strong_count() > 0;
    let get = |c: &mut Cache, f: &[u8]| Rc::downgrade(&c.get(f).unwrap());
    assert!(!is_live(&Weak::new()));

    // Blood keeps the program's own formats in front of the others; here they never enter
    // the cache. A hit returns the same format and adds nothing.
    let hc = get(&mut cache, b"const=%s");
    assert!(get(&mut cache, b"const=%s").ptr_eq(&hc) && cache.0.len() == 1);
    let mut cache = Cache::new();

    // Fill all 256 slots.
    let (f0, f1, f2) = (
        make_numbered_fmt(0),
        make_numbered_fmt(1),
        make_numbered_fmt(2),
    );
    let h0 = get(&mut cache, &f0);
    let h1 = get(&mut cache, &f1);
    let h2 = get(&mut cache, &f2);
    for k in 3..256 {
        cache.get(&make_numbered_fmt(k)).unwrap();
    }
    assert!(cache.0.len() == lru::MAX_ENTRIES);

    // Refresh `h0` and pin `h1`; `h2` is now the oldest one that is free.
    assert!(get(&mut cache, &f0).ptr_eq(&h0));
    let pin1 = h1.upgrade().unwrap();

    // A bad format does not evict `h2`.
    assert!(cache.get(b"%q").is_err());
    assert!(is_live(&h2));

    // One more evicts `h2`.
    let h_new = get(&mut cache, &make_numbered_fmt(999));
    assert!(cache.0.len() == lru::MAX_ENTRIES);
    assert!(is_live(&h0));
    assert!(is_live(&h1));
    assert!(!is_live(&h2));
    assert!(is_live(&h_new));
    assert!(h2.upgrade().is_none());
    drop(pin1);

    // Pinning all of them makes a miss fail.
    let mut pins = vec![cache.get(&f0).unwrap(), cache.get(&f1).unwrap()];
    pins.extend((3..256).map(|k| cache.get(&make_numbered_fmt(k)).unwrap()));
    pins.push(cache.get(&make_numbered_fmt(999)).unwrap());
    assert!(pins.len() == lru::MAX_ENTRIES && cache.0.len() == lru::MAX_ENTRIES);
    assert!(cache.get(b"overflow=%d").is_err());

    // Two entries of 5 MB exceed 8 MiB, so the first is evicted.
    let mut bcache = Cache::new();
    let big1 = vec![b'a'; 5_000_000];
    let big2 = vec![b'b'; 5_000_000];
    let hb1 = get(&mut bcache, &big1);
    let hb2 = get(&mut bcache, &big2);
    assert!(!is_live(&hb1));
    assert!(is_live(&hb2));

    // With `hb2` pinned, `big1` is refused and nothing else is evicted for it.
    let h_small = get(&mut bcache, b"small=%d");
    let pin = hb2.upgrade().unwrap();
    assert!(bcache.get(&big1).is_err());
    assert!(is_live(&hb2));
    assert!(is_live(&h_small));
    assert!(bcache.0.len() == 2);
    drop(pin);

    // One format beyond the limit fails without disturbing the others.
    let big1 = vec![b'a'; 8_500_000];
    assert!(bcache.get(&big1).is_err());
    assert!(is_live(&hb2));
    assert!(is_live(&h_small));
    assert!(bcache.0.len() == 2);
}

fn exercise_fmt_zero_alloc(cache: &mut Cache) {
    fn next(c: &Cache) -> Option<&[u8]> {
        c.0.next_victim().map(|k| &k[..])
    }
    assert!(next(cache) == Some(b"two=%d"));
    let live = cache.0.get(&b"two=%d"[..]).unwrap();
    assert!(next(cache) == Some(b"three=%d"));
    assert!(cache.0.get(&b"none=%d"[..]).is_none());
    drop(live);
    // The lookup made it the latest one, so the order starts again after the others.
    for k in [&b"three=%d"[..], b"one=%d", b"four=%d"] {
        assert!(cache.get(k).is_ok());
    }
    assert!(next(cache) == Some(b"two=%d"));

    let pins = [
        cache.get(b"two=%d").ok(),
        cache.get(b"one=%d").ok(),
        cache.get(b"three=%d").ok(),
        cache.get(b"four=%d").ok(),
    ];
    assert!(pins.iter().all(Option::is_some) && next(cache).is_none());

    // Blood passes a canonical integer on as text. Here every number is printed anew, so
    // the results are compared.
    let mut buf = [0; 24];
    for (s, canonical) in [
        ("42", true),
        ("-42", true),
        ("007", false),
        ("-0", false),
        ("12a", false),
        ("0", true),
        ("+7", false),
        ("", false),
    ] {
        let x = num::to_num(s.as_bytes()) as i64;
        assert!((num::fmt_i64(x, &mut buf) == s.as_bytes()) == canonical);
    }

    let utf_bytes = b"\xc3\xa9x";
    assert!(utf_prefix_and_count(utf_bytes, true, 1, UTF8) == (2, 1));
    assert!(utf_prefix_and_count(utf_bytes, false, 0, UTF8) == (3, 2));
    assert!(utf_prefix_and_count(utf_bytes, true, 1, SINGLE) == (1, 1));
    assert!(utf_prefix_and_count(utf_bytes, false, 0, SINGLE) == (3, 3));
}

#[test]
fn bawk2_fmt_entry_points_perform_zero_heap_allocations() {
    let mut cache = Cache::new();
    for f in [&b"two=%d"[..], b"three=%d", b"one=%d", b"four=%d"] {
        cache.get(f).unwrap();
    }
    without_heap(|| exercise_fmt_zero_alloc(&mut cache));
}
