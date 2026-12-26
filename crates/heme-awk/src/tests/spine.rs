//! Port of `spine_tests.blood`: values, strings, the lexer and the command line.

use super::*;
use crate::array::{Array, Key};
use crate::ast::RelOp;
use crate::bstr::Str;
use crate::lexer::{Lexer, Tok};
use crate::record::{Record, Split};
use crate::value::{Value, View};
use crate::vm::ported::{eval_rel, exact_int};

fn mk_slice_bytes(s: impl AsRef<[u8]>) -> Vec<u8> {
    s.as_ref().to_vec()
}

fn run_cli<const N: usize>(args: [&str; N]) -> (u8, String) {
    let (code, out, _) = vt_cli(args, "");
    (code, out)
}

fn utf_char_len(s: impl AsRef<[u8]>, utf8: bool) -> usize {
    utf::char_len(s.as_ref(), utf8)
}

/// Where a string's text is, to tell sharing and reuse from copying.
fn id(s: &Str) -> *const u8 {
    s.as_bytes().as_ptr()
}

fn text(v: &Value) -> &[u8] {
    match v {
        Value::Str(s) | Value::Input(s) => s.as_bytes(),
        _ => panic!("not a string"),
    }
}

/// Blood also checks its 68 opcode numbers. Instructions are a Rust enum here, twice as
/// wide, with no numbers of their own.
#[test]
fn val_and_instr_layouts_and_op_u8_tag_round_trip() {
    assert!(size_of::<Value>() == 16);
    assert!(align_of::<Value>() == 8);

    let neg = |x: f64| -x;
    assert!(neg(0.0).to_bits() == 1 << 63);
    assert!(neg(neg(0.0)).to_bits() == 0);
    assert!(exact_int(-0.0).is_none());
    assert!(exact_int(42.0) == Some(42));
}

/// Blood's reference counts saturate and then keep a string forever. Here they are checked
/// and overflowing one is a panic, so that part has no counterpart.
#[test]
fn strpool_retain_release_cow_self_concat_move_slot_and_immortal_saturation() {
    let live = bstr::live();

    // Unique allocation + retain/release.
    let mut s = Str::new(b"hi");
    assert!(s.refs() == 1);

    // Shared CoW: t = s; s = s "a" leaves t untouched and releases old s once.
    let mut t = s.clone();
    let s_id = id(&s);
    assert!(s.refs() == 2 && id(&t) == s_id);
    let mut moved_s = std::mem::replace(&mut s, Str::EMPTY);
    assert!(s.len() == 0);
    moved_s.push(b"a");
    assert!(id(&moved_s) != s_id);
    s = moved_s;
    assert!(t.refs() == 1);
    assert!(s.refs() == 1);
    assert!(eq(t.as_bytes(), "hi"));
    assert!(eq(s.as_bytes(), "hia"));

    // Unique in-place concat reuses the allocation.
    let forked_id = id(&s);
    s.push(b"a");
    assert!(id(&s) == forked_id);
    assert!(eq(s.as_bytes(), "hiaa"));

    // Self-concat: t = t t forks safely.
    t = Str::concat(&[t.as_bytes(), t.as_bytes()]);
    assert!(eq(t.as_bytes(), "hihi"));
    assert!(bstr::live() == live + 2);

    // In-place concat of another string.
    s.push(t.as_bytes());
    assert!(id(&s) == forked_id);
    assert!(eq(s.as_bytes(), "hiaahihi"));

    drop(s);
    drop(t);
    assert!(bstr::live() == live);
}

#[test]
fn utf_index_empty_utf_8_malformed_byte_and_linear_periodic_search() {
    assert!(utf_index("", "", UTF8) == 1);
    assert!(utf_index("", "", SINGLE) == 1);
    assert!(utf_index("abc", "", UTF8) == 1);
    assert!(utf_index("", "a", UTF8) == 0);

    // "café": 'c'(1) 'a'(2) 'f'(3) 'é'(4) in UTF-8; 5 bytes in Single.
    let cafe = mk_slice_bytes([b'c', b'a', b'f', 0xc3u8, 0xa9u8]);
    let e_acute = mk_slice_bytes([0xc3u8, 0xa9u8]);
    assert!(utf_char_len(&cafe[..], UTF8) == 4);
    assert!(utf_char_len(&cafe[..], SINGLE) == 5);
    assert!(utf_index(&cafe[..], &e_acute[..], UTF8) == 4);

    // Malformed byte 0xff is counted as one isolated character unit.
    let bad = mk_slice_bytes([b'a', 0xffu8, 0xc3u8, 0xa9u8, b'z']);
    let ff = mk_slice_bytes([0xffu8]);
    let cont = mk_slice_bytes([0xa9u8]);
    assert!(utf_char_len(&bad[..], UTF8) == 4);
    assert!(utf_index(&bad[..], &ff[..], UTF8) == 2);
    assert!(utf_index(&bad[..], &e_acute[..], UTF8) == 3);
    assert!(utf_index(&bad[..], "z", UTF8) == 4);
    // Continuation byte inside valid 'é' is NOT a character boundary in UTF-8 mode.
    assert!(utf_index(&bad[..], &cont[..], UTF8) == 0);

    // Periodic adversarial haystack: "a" * 20000 + "b", needle: "a" * 10000 + "b".
    let mut hay = Vec::<u8>::with_capacity(20001);
    for _ in 0..20000 {
        hay.push(b'a')
    }
    hay.push(b'b');
    let mut needle = Vec::<u8>::with_capacity(10001);
    for _ in 0..10000 {
        needle.push(b'a')
    }
    needle.push(b'b');
    let mut miss = Vec::<u8>::with_capacity(10001);
    for _ in 0..10000 {
        miss.push(b'a')
    }
    miss.push(b'c');
    assert!(utf_index(&hay[..], &needle[..], SINGLE) == 10001);
    assert!(utf_index(&hay[..], &miss[..], SINGLE) == 0);
    assert!(utf_index(&hay[..], &needle[..], UTF8) == 10001);
}

fn lexer(src: &'static str, posix: bool) -> Lexer<'static> {
    Lexer {
        src: src.as_bytes(),
        pos: 0,
        line: 1,
        posix,
    }
}

#[test]
fn lexer_handles_funccallident_posix_func_regex_brackets_escapes_and_operators() {
    let mut lx = lexer("f(1) f (1) >= !~ func next nextfile \"\\101\\x42\"", false);
    assert!(matches!(lx.next().unwrap().tok, Tok::FuncIdent(_)));
    assert!(matches!(lx.next().unwrap().tok, Tok::P("(")));
    assert!(matches!(lx.next().unwrap().tok, Tok::Number(_)));
    assert!(matches!(lx.next().unwrap().tok, Tok::P(")")));
    assert!(matches!(lx.next().unwrap().tok, Tok::Ident(_)));
    assert!(matches!(lx.next().unwrap().tok, Tok::P("(")));
    assert!(matches!(lx.next().unwrap().tok, Tok::Number(_)));
    assert!(matches!(lx.next().unwrap().tok, Tok::P(")")));
    assert!(matches!(lx.next().unwrap().tok, Tok::P(">=")));
    assert!(matches!(lx.next().unwrap().tok, Tok::P("!~")));
    assert!(matches!(lx.next().unwrap().tok, Tok::P("function")));
    assert!(matches!(lx.next().unwrap().tok, Tok::P("next")));
    assert!(matches!(lx.next().unwrap().tok, Tok::P("nextfile")));
    let st = lx.next().unwrap();
    assert!(matches!(st.tok, Tok::Str(s) if s == b"AB"));
    assert!(matches!(lx.next().unwrap().tok, Tok::Eof));

    // Under --posix, `func` is a normal identifier, not KwFunction.
    let mut plx = lexer("func function", true);
    assert!(matches!(plx.next().unwrap().tok, Tok::Ident(_)));
    assert!(matches!(plx.next().unwrap().tok, Tok::P("function")));

    // Regex scanning allows unescaped `/` inside `[...]` and unescapes `\/`.
    let mut rlx = lexer("/[/]/ /a\\/b/ /[[:alpha:]\\/]x/", true);
    let s1 = rlx.next().unwrap();
    assert!(matches!(s1.tok, Tok::P("/")));
    let b1 = rlx.regex(s1.start, s1.line).unwrap();
    assert!(eq(&b1[..], "[/]"));
    let s2 = rlx.next().unwrap();
    let b2 = rlx.regex(s2.start, s2.line).unwrap();
    assert!(eq(&b2[..], "a/b"));
    let s3 = rlx.next().unwrap();
    let b3 = rlx.regex(s3.start, s3.line).unwrap();
    assert!(eq(&b3[..], "[[:alpha:]/]x"));
}

#[test]
fn end_to_end_exec_raw_args_smoke_tests() {
    let (c1, o1) = run_cli(["BEGIN { print 1 }"]);
    assert!(c1 == 0u8 && o1 == "1\n");
    let (c2, o2) = run_cli(["BEGIN { print \"hi\" }"]);
    assert!(c2 == 0u8 && o2 == "hi\n");
    let (c3, o3) = run_cli(["BEGIN { print 1, \"hi\" }"]);
    assert!(c3 == 0u8 && o3 == "1 hi\n");
    let (cv, ov) = run_cli(["--version"]);
    assert!(cv == 0u8 && ov == concat!("hawk ", env!("CARGO_PKG_VERSION"), "\n"));
}

#[test]
fn utf_index_rejects_truncated_utf_8_lead_end_matches_in_probe_and_kmp_paths() {
    let e_acute = mk_slice_bytes([0xc3u8, 0xa9u8]);
    let lead_c3 = mk_slice_bytes([0xc3u8]);
    assert!(utf_index(&e_acute[..], &lead_c3[..], UTF8) == 0);

    let e_then_c3 = mk_slice_bytes([0xc3u8, 0xa9u8, 0xc3u8]);
    assert!(utf_index(&e_then_c3[..], &lead_c3[..], UTF8) == 2);

    let euro = mk_slice_bytes([0xe2u8, 0x82u8, 0xacu8]);
    let euro_pre = mk_slice_bytes([0xe2u8, 0x82u8]);
    assert!(utf_index(&euro[..], &euro_pre[..], UTF8) == 0);

    let grin = mk_slice_bytes([0xf0u8, 0x9fu8, 0x98u8, 0x80u8]);
    let grin_pre = mk_slice_bytes([0xf0u8, 0x9fu8, 0x98u8]);
    assert!(utf_index(&grin[..], &grin_pre[..], UTF8) == 0);

    let trunc_hay = mk_slice_bytes([0xf0u8, 0x9fu8, 0x98u8, b'a']);
    assert!(utf_index(&trunc_hay[..], &grin_pre[..], UTF8) == 1);

    let e_plus_cont = mk_slice_bytes([0xc3u8, 0xa9u8, 0xa9u8]);
    assert!(utf_index(&e_plus_cont[..], &e_acute[..], UTF8) == 1);

    let overlong = mk_slice_bytes([0xe0u8, 0x80u8, 0x80u8]);
    let overlong_pre = mk_slice_bytes([0xe0u8, 0x80u8]);
    assert!(utf_index(&overlong[..], &overlong_pre[..], UTF8) == 1);

    // 6 copies of 'é' followed by lone 0xc3 forces utf_kmp_index after 4 failed probes.
    let mut many_e = Vec::<u8>::with_capacity(13);
    for _ in 0..6 {
        many_e.push(0xc3u8);
        many_e.push(0xa9u8);
    }
    many_e.push(0xc3u8);
    assert!(utf_index(&many_e[..], &lead_c3[..], UTF8) == 7);
}

#[test]
fn pin_slot_uses_record_relative_offsets_before_and_after_detach_rec0() {
    let live = bstr::live();
    let reader_buf = b"xxxxhello world";
    let mut rec = Record::new(UTF8, 0, None);
    rec.set_borrowed((4, 15), &Split::Blanks);

    // Borrowed record (from 4 on): $2 -> "world".
    rec.prepare(2, reader_buf, b" ", b"%.6g");
    let pinned = |v: View| match v {
        View::Input(s) if v.is_numeric_looking().is_none() => Value::input(s),
        _ => panic!("not a string"),
    };
    let s_borrowed = pinned(rec.view(2, reader_buf));
    assert!(eq(text(&s_borrowed), "world"));

    // Detaching copies the record and keeps $2 -> "world".
    rec.detach(reader_buf);
    let s_owned = pinned(rec.view(2, b""));
    assert!(eq(text(&s_owned), "world"));
    drop((s_borrowed, s_owned, rec));
    assert!(bstr::live() == live);
}

#[test]
fn eval_rel_vals_scratch_string_fast_paths_and_shared_empty_concat() {
    let c10 = Value::str(b"10");
    let d10 = Value::str(b"10");
    let d2 = Value::str(b"2");
    let sn10 = Value::input(b"10");
    let empty_s = Value::Str(Str::EMPTY);

    // The same string, Str vs Str, Str vs Strnum, Str vs Uninit.
    assert!(eval_rel(RelOp::Eq, &d10, &d10.clone()));
    assert!(eval_rel(RelOp::Eq, &c10, &d10));
    assert!(eval_rel(RelOp::Lt, &d10, &d2));
    assert!(eval_rel(RelOp::Eq, &d10, &sn10));
    assert!(eval_rel(RelOp::Eq, &empty_s, &Value::Uninit));
    assert!(eval_rel(RelOp::Gt, &d10, &Value::Uninit));

    // Str vs a number (single-side formatting).
    assert!(eval_rel(RelOp::Lt, &Value::Num(10.0), &d2));
    assert!(eval_rel(RelOp::Gt, &d2, &Value::Num(10.0)));
    assert!(eval_rel(RelOp::Eq, &Value::Num(10.0), &c10));

    // Appending "" to a shared string keeps it shared.
    let Value::Str(mut moved) = d10 else {
        unreachable!()
    };
    let shared = moved.clone();
    let orig_id = id(&moved);
    assert!(moved.refs() == 2);
    moved.push(b"");
    assert!(id(&moved) == orig_id);
    assert!(moved.refs() == 2 && id(&shared) == orig_id);
}

/// Blood caches a hash with each string. Strings have none here, so what remains to check
/// is that a lookup always goes by the current text.
#[test]
fn strpool_cached_siphash_invalidates_on_in_place_concat_replace_bytes_and_release_reuse() {
    let live = bstr::live();
    let mut a = Array::default();
    for k in ["alpha", "alpha_beta", "gamma", "delta"] {
        *a.entry(Key::Text(k.as_bytes())) = Value::Num(k.len() as f64);
    }
    let find = |s: &Str| a.get(Key::Text(s.as_bytes())).map(Value::num);
    let mut s = Str::new(b"alpha");
    assert!(find(&s) == Some(5.0));

    // In-place concat.
    let old = id(&s);
    s.push(b"_beta");
    assert!(id(&s) == old && find(&s) == Some(10.0));

    // In-place replacement.
    s.assign(b"gamma");
    assert!(id(&s) == old && find(&s) == Some(5.0) && eq(s.as_bytes(), "gamma"));

    // A string that was released and made again.
    drop(s);
    let s = Str::new(b"delta");
    assert!(find(&s) == Some(5.0) && eq(s.as_bytes(), "delta"));

    // Another array has a hash seed of its own.
    let mut b = Array::default();
    *b.entry(Key::Text(s.as_bytes())) = Value::Num(1.0);
    assert!(b.get(Key::Text(b"delta")).map(Value::num) == Some(1.0));
    drop((a, b, s));
    assert!(bstr::live() == live);
}

fn run_cli_in_fs<const N: usize>(fs: &MemFs, args: [&str; N]) -> (u8, String, String) {
    sys::with(|w| {
        w.stdout.clear();
        w.stderr.clear();
    });
    let code = fs.exec(&args);
    (code, lossy(fs.stdout()), lossy(fs.stderr()))
}

#[test]
fn cli_program_spans_report_local_eof_lines_for_single_and_multi_part_e_f_inputs() {
    {
        let fs = MemFs::new();
        fs.write("/begin_no_nl.awk", "BEGIN");
        fs.write("/begin_nl.awk", "BEGIN\n");
        fs.write("/ok_no_nl.awk", "BEGIN { print 1 }");
        fs.write("/ok_nl.awk", "BEGIN { print 1 }\n# note\n");
        fs.write("/end_no_nl.awk", "END");
        fs.write("/end_nl.awk", "END\n");
        fs.write("/end_two.awk", "END {\n  @");

        // Single -f with and without trailing newline matches single -e.
        let (c1, _, e1) = run_cli_in_fs(&fs, ["-f", "/begin_no_nl.awk"]);
        assert!(
            c1 == 2u8
                && e1
                    == "hawk: syntax error at source line 1 source file /begin_no_nl.awk: expected '{' after BEGIN\n"
        );
        let (c2, _, e2) = run_cli_in_fs(&fs, ["-f", "/begin_nl.awk"]);
        assert!(
            c2 == 2u8
                && e2
                    == "hawk: syntax error at source line 2 source file /begin_nl.awk: expected '{' after BEGIN\n"
        );
        let (c3, _, e3) = run_cli_in_fs(&fs, ["-e", "BEGIN"]);
        assert!(
            c3 == 2u8 && e3 == "hawk: syntax error at source line 1: expected '{' after BEGIN\n"
        );
        let (c4, _, e4) = run_cli_in_fs(&fs, ["-e", "BEGIN\n"]);
        assert!(
            c4 == 2u8 && e4 == "hawk: syntax error at source line 2: expected '{' after BEGIN\n"
        );

        // Multi-part -f/-f across trailing-newline combinations.
        let (c5, _, e5) = run_cli_in_fs(&fs, ["-f", "/ok_no_nl.awk", "-f", "/end_no_nl.awk"]);
        assert!(
            c5 == 2u8
                && e5
                    == "hawk: syntax error at source line 1 source file /end_no_nl.awk: expected '{' after END\n"
        );
        let (c6, _, e6) = run_cli_in_fs(&fs, ["-f", "/ok_nl.awk", "-f", "/end_no_nl.awk"]);
        assert!(
            c6 == 2u8
                && e6
                    == "hawk: syntax error at source line 1 source file /end_no_nl.awk: expected '{' after END\n"
        );
        let (c7, _, e7) = run_cli_in_fs(&fs, ["-f", "/ok_no_nl.awk", "-f", "/end_nl.awk"]);
        assert!(
            c7 == 2u8
                && e7
                    == "hawk: syntax error at source line 2 source file /end_nl.awk: expected '{' after END\n"
        );
        let (c8, _, e8) = run_cli_in_fs(&fs, ["-f", "/ok_nl.awk", "-f", "/end_nl.awk"]);
        assert!(
            c8 == 2u8
                && e8
                    == "hawk: syntax error at source line 2 source file /end_nl.awk: expected '{' after END\n"
        );
        let (c9, _, e9) = run_cli_in_fs(&fs, ["-f", "/ok_nl.awk", "-f", "/end_two.awk"]);
        assert!(c9 == 2u8 && e9.contains("at source line 2 source file /end_two.awk"));

        // Multi-part -e/-e and mixed -f/-e keep separators and file-local EOF lines.
        let (c10, _, e10) = run_cli_in_fs(&fs, ["-e", "BEGIN { print 1 }", "-e", "END"]);
        assert!(
            c10 == 2u8
                && e10
                    == "hawk: syntax error at source line 1 source file <command-line>: expected '{' after END\n"
        );
        let (c11, _, e11) = run_cli_in_fs(&fs, ["-e", "BEGIN { print 1 }\n", "-e", "END\n"]);
        assert!(
            c11 == 2u8
                && e11
                    == "hawk: syntax error at source line 2 source file <command-line>: expected '{' after END\n"
        );
        let (c12, _, e12) = run_cli_in_fs(&fs, ["-f", "/ok_nl.awk", "-e", "END"]);
        assert!(
            c12 == 2u8
                && e12
                    == "hawk: syntax error at source line 1 source file <command-line>: expected '{' after END\n"
        );
        let (c13, _, e13) =
            run_cli_in_fs(&fs, ["-e", "BEGIN { print 1 } # c", "-f", "/end_no_nl.awk"]);
        assert!(
            c13 == 2u8
                && e13
                    == "hawk: syntax error at source line 1 source file /end_no_nl.awk: expected '{' after END\n"
        );
        let (c14, o14, e14) = run_cli_in_fs(
            &fs,
            ["-e", "BEGIN { print 1 } # c", "-e", "END { print 2 }"],
        );
        assert!(c14 == 0u8 && o14 == "1\n2\n" && e14.is_empty());
    }

    // Fallback past last span end reports a line relative to the last span without underflow.
    let source = |parts: &[(&str, u32)]| crate::Source {
        text: vec![],
        parts: parts.iter().map(|p| (p.0.to_string(), p.1)).collect(),
    };
    let spans = source(&[("a.awk", 1), ("b.awk", 4)]);
    assert!(spans.locate(6) == "at source line 3 source file b.awk");
    let spans2 = source(&[("a.awk", 2), ("b.awk", 4)]);
    assert!(spans2.locate(1) == "at source line 1 source file b.awk");
}

#[test]
fn utf_ascii_case_inplace_covers_lengths_0_66_ascii_boundaries_and_high_bytes() {
    let mut checked = 0;
    let seed = [
        0x00u8, 0x3fu8, b'@', b'A', b'M', b'Z', b'[', b'`', b'a', b'm', b'z', b'{', 0x7fu8, 0x80u8,
        0xc3u8, 0xffu8,
    ];
    for n in 0..=66 {
        let mut src = Vec::<u8>::with_capacity(n);
        for i in 0..n {
            src.push(seed[(i + n) % 16]);
        }
        let mut lo_buf = vec![];
        utf_tolower_into(&src, SINGLE, &mut lo_buf);
        let mut hi_buf = vec![];
        utf_toupper_into(&src, SINGLE, &mut hi_buf);
        let s = &src[..];
        let lv = &lo_buf[..];
        let hv = &hi_buf[..];
        for i in 0..n {
            let c = s[i];
            let exp_lo = if c.is_ascii_uppercase() { c + 32u8 } else { c };
            let exp_hi = if c.is_ascii_lowercase() { c - 32u8 } else { c };
            assert!(lv[i] == exp_lo);
            assert!(hv[i] == exp_hi);
            checked += 1;
        }
    }
    assert!(checked == 67 * 33);

    // Verify utf_tolower_into / utf_toupper_into under Encoding.Single on all 256 byte values.
    let mut all = Vec::<u8>::with_capacity(256);
    for b in 0..256 {
        all.push(b as u8)
    }
    let mut out_lo = Vec::<u8>::new();
    let mut out_hi = Vec::<u8>::new();
    utf_tolower_into(&all[..], SINGLE, &mut out_lo);
    utf_toupper_into(&all[..], SINGLE, &mut out_hi);
    assert!(out_lo.len() == 256 && out_hi.len() == 256);
    let olv = &out_lo[..];
    let ohv = &out_hi[..];
    let mut all_ok = true;
    for b in 0..256 {
        let c = b as u8;
        let el = if c.is_ascii_uppercase() { c + 32u8 } else { c };
        let eh = if c.is_ascii_lowercase() { c - 32u8 } else { c };
        if olv[b] != el || ohv[b] != eh {
            all_ok = false
        }
    }
    assert!(all_ok);
    // Explicit empty-slice call is a no-op.
    let mut empty_b = vec![];
    utf_tolower_into("", SINGLE, &mut empty_b);
    utf_toupper_into("", SINGLE, &mut empty_b);
    assert!(empty_b.is_empty());
}

#[test]
fn utf_index_encoding_single_short_2_and_3_byte_needles() {
    // Shorter haystack than needle
    assert!(utf_index("", "ab", SINGLE) == 0);
    assert!(utf_index("a", "ab", SINGLE) == 0);
    assert!(utf_index("", "abc", SINGLE) == 0);
    assert!(utf_index("ab", "abc", SINGLE) == 0);

    // Exact, start, middle, and end-of-haystack matches
    assert!(utf_index("xy", "xy", SINGLE) == 1);
    assert!(utf_index("xyz", "xy", SINGLE) == 1);
    assert!(utf_index("xyz", "yz", SINGLE) == 2);
    assert!(utf_index("abxy", "xy", SINGLE) == 3);
    assert!(utf_index("xyz", "xyz", SINGLE) == 1);
    assert!(utf_index("abcxyz", "xyz", SINGLE) == 4);
    assert!(utf_index("axbyczxyz", "xyz", SINGLE) == 7);

    // Near-misses at end of haystack
    assert!(utf_index("abx", "xy", SINGLE) == 0);
    assert!(utf_index("abxy", "xyz", SINGLE) == 0);
    assert!(utf_index("abx", "xyz", SINGLE) == 0);
    assert!(utf_index("xxxxx", "xy", SINGLE) == 0);
    assert!(utf_index("xxxxx", "xxy", SINGLE) == 0);
    assert!(utf_index("xxxxy", "xxy", SINGLE) == 3);

    // Repeated prefixes
    assert!(utf_index("aaab", "aab", SINGLE) == 2);
    assert!(utf_index("aaaab", "aab", SINGLE) == 3);
    assert!(utf_index("baaa", "aa", SINGLE) == 2);
    assert!(utf_index("baaaa", "aaa", SINGLE) == 2);
    assert!(utf_index("aababa", "aba", SINGLE) == 2);

    // NUL and high bytes under Encoding.Single
    let raw_h = mk_slice_bytes([0xffu8, 0x00u8, 0x00u8, 0x01u8, 0x80u8, 0xfeu8]);
    let n2 = mk_slice_bytes([0x80u8, 0xfeu8]);
    let n3 = mk_slice_bytes([0x00u8, 0x01u8, 0x80u8]);
    let nm = mk_slice_bytes([0x80u8, 0xffu8]);
    assert!(utf_index(&raw_h[..], &n2[..], SINGLE) == 5);
    assert!(utf_index(&raw_h[..], &n3[..], SINGLE) == 3);
    assert!(utf_index(&raw_h[..], &nm[..], SINGLE) == 0);
}
