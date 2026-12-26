//! The whole-buffer plans against the VM, and the search without case.
use super::tables::*;
use super::*;
use crate::fast::SliceOp;
use crate::needle::Needle;
use crate::regex::Regex;

/// Where `needle` is at or after `from`, or the length of `hay`.
pub fn icase_find_from(hay: &[u8], from: usize, needle: &[u8]) -> usize {
    let starts = (hay.len() + 1).saturating_sub(needle.len());
    let found = budget_after(Needle::new(needle, true), |n| n.find(hay, from, starts));
    found.unwrap_or(hay.len())
}

/// `f` must not allocate.
fn budget_after<A, T>(a: A, f: impl FnOnce(&A) -> T) -> T {
    budget(|| f(&a))
}

/// Blood's search returns one more than the length when there is no match, and `from` for an
/// empty needle.
pub fn find_literal_icase(hay: &[u8], from: usize, needle: &[u8]) -> usize {
    if needle.is_empty() {
        return from;
    }
    match icase_find_from(hay, from, needle) {
        p if p == hay.len() => hay.len() + 1,
        p => p,
    }
}

/// The first regex of a script.
fn regex_of(script: &str, c: Cfg) -> Regex {
    parse_prog(script, c).regexes.swap_remove(0)
}

/// The first member and the length of the range `[a-b]` in `[a-b]+`.
fn range_of(script: &str, c: Cfg) -> Option<(u8, u8)> {
    regex_of(script, c).as_run()?.0.as_range()
}

fn make_decoy_buf(a: (usize, &[u8]), b: (usize, &[u8])) -> Vec<u8> {
    let mut buf = vec![b'x'; 96];
    for (at, text) in [a, b] {
        buf[at..at + 3].copy_from_slice(text);
    }
    buf
}

#[test]
fn fast_paths_a_through_e2_match_the_vm_across_terminated_chomped_and_nul_inputs() {
    let bre = cfg();
    let nul_bre = Cfg { sep: 0, ..cfg() };
    assert!(matches!(
        plan_of("s/a/A/g;s/b/B/g", bre),
        Some(Plan::LiteralChain)
    ));
    assert!(matches!(
        plan_of("y/abc/xyz/", bre),
        Some(Plan::Translit(_))
    ));
    assert!(matches!(
        plan_of("/foo/d", bre),
        Some(Plan::Filter { keep: false, .. })
    ));
    assert!(matches!(
        plan_of("#n\n/foo/p", bre),
        Some(Plan::Filter { keep: true, .. })
    ));
    assert!(matches!(
        plan_of("#n\n2,3p", bre),
        Some(Plan::Slice {
            op: SliceOp::Print,
            from: 2,
            to: 3,
            ..
        })
    ));
    assert!(matches!(
        plan_of("2,3d", bre),
        Some(Plan::Slice {
            op: SliceOp::Delete,
            ..
        })
    ));
    assert!(matches!(
        plan_of("3q", bre),
        Some(Plan::Slice {
            op: SliceOp::Quit(_),
            ..
        })
    ));
    assert!(matches!(plan_of("s/[0-9]/N/g", bre), Some(Plan::Subst(_))));
    assert!(matches!(
        plan_of("s/a/b/;s/c/d/", bre),
        Some(Plan::Pipeline)
    ));
    assert!(matches!(
        plan_of("s/,/\\n/;y/\\n/X/", bre),
        Some(Plan::Pipeline)
    ));

    {
        let _world = world::enter();
        let pairs = [
            ("s/a/A/g;s/b/B/g", "abab\n"),
            ("s/a/A/g;s/b/B/g", "abab"),
            ("s/a/A/g;s/b/B/g", "abab\ncd\n"),
            ("y/abc/xyz/", "abcabc\n"),
            ("y/abc/xyz/", "cab"),
            ("/foo/d", "foo\nbar\nfood\n"),
            ("/foo/d", "foo\nbar\n"),
            ("#n\n/foo/p", "foo\nbar\nfood"),
            ("#n\n2,3p", "1\n2\n3\n4\n"),
            ("2,3d", "1\n2\n3\n4"),
            ("s/[0-9]/N/g", "a1b2c3\n"),
            ("s/[0-9]/N/g", "x9"),
            ("s/a/b/;s/c/d/", "a c\nx\n"),
        ];
        for (s, inp) in pairs {
            assert_fast_matches_vm(s, inp, bre)
        }
        assert_fast_matches_vm("s/a/b/;s/c/d/", "ca", bre);
        assert_fast_matches_vm("s/a/A/g;s/b/B/g", nul_records(&["ab", "ab"]), nul_bre);
        assert_fast_matches_vm("y/a/b/", nul_records(&["a", "a"]), nul_bre);
        assert_fast_matches_vm("/foo/d", nul_records(&["foo", "bar"]), nul_bre);
        assert_fast_matches_vm("2,3d", nul_records(&["1", "2", "3", "4"]), nul_bre);
        assert_fast_matches_vm("s/[0-9]/N/g", nul_records(&["1", "2"]), nul_bre);
        assert_fast_matches_vm("s/a/b/;s/c/d/", nul_records(&["ac", "x"]), nul_bre);

        assert_fast_eq("s/,/\\n/;y/\\n/X/", "a,b\nc,d\n", "aXb\ncXd\n", bre);
        assert_fast_eq("s/,/\\n/;y/\\n/X/", "a,b", "aXb", bre);
        assert_fast_eq("s/a/A/;s/,/\\n/;y/\\n/X/", "a,b\n", "AXb\n", bre);
        assert_fast_eq("y/\\n/X/;s/a/b/", "a\nb\n", "b\nb\n", bre);
        assert_fast_eq("y/\\n/X/", "a\nb\n", "a\nb\n", bre);

        let raw_script = "s/,/\\x00/;y/\0/X/";
        assert!(matches!(plan_of(raw_script, nul_bre), Some(Plan::Pipeline)));
        assert_fast_eq(
            raw_script,
            nul_records(&["a,b", "c,d"]),
            nul_records(&["aXb", "cXd"]),
            nul_bre,
        );
    }
}

#[test]
fn fast_path_e1_engines_and_e2_anchors_match_the_vm_across_block_boundaries() {
    let bre = cfg();
    let ere = Cfg {
        dialect: Dialect::Ere,
        ..cfg()
    };

    let kv = "s/([a-z]+)=([0-9]+)/\\2:\\1/g";
    assert_eq!(parse_prog(kv, ere).regexes.len(), 1);
    assert!(regex_of(kv, ere).as_pair().is_some());
    assert!(matches!(plan_of(kv, ere), Some(Plan::Subst(_))));

    let plain = "s/[a-z]+=[0-9]+/X/g";
    assert!(
        regex_of(plain, ere)
            .as_pair()
            .is_some_and(|p| p.groups == [0, 0])
    );
    let nth = "s/([a-z]+)=([0-9]+)/\\2:\\1/2";
    assert!(plan_of(nth, ere).is_none());
    let nthg = "s/([a-z]+)=([0-9]+)/\\2:\\1/2g";
    assert!(regex_of(nthg, ere).as_pair().is_some());
    let kv_case = "s/([A-Za-z]+)=([0-9]+)/\\U\\2:\\L\\1/g";
    assert!(
        regex_of(kv_case, ere)
            .as_pair()
            .is_some_and(|p| p.byte == b'=')
    );
    let digits = "s/[0-9]+/N/g";
    assert_eq!(range_of(digits, ere), Some((b'0', 9)));
    let lower = "s/[a-z]+/W/g";
    assert!(range_of(lower, ere).is_some());
    let star = "s/[0-9][0-9]*/N/g";
    assert!(regex_of(star, ere).as_run().is_some());

    let head = "s/^/[LOG] /g";
    assert!(regex_of(head, bre).is_anchor_start());
    assert!(matches!(plan_of(head, bre), Some(Plan::Subst(_))));

    let tail = "s/$/!/g";
    assert!(regex_of(tail, bre).is_anchor_end());

    assert!(matches!(plan_of("s/^/[LOG] /", bre), Some(Plan::Subst(_))));
    assert!(matches!(plan_of("s/$/!/", bre), Some(Plan::Subst(_))));
    assert!(matches!(
        plan_of("s/foo/bar/g;/DEBUG/d;s/^/[LOG] /", bre),
        Some(Plan::Pipeline)
    ));

    let a63 = keep("a".repeat(63));
    let b60 = keep("b".repeat(60));
    let a70 = keep("a".repeat(70));
    let z60 = keep("Z".repeat(60));
    let q60 = keep("q".repeat(60));
    let z10 = keep("Z".repeat(10));

    {
        let _world = world::enter();
        assert_fast_eq(kv, "foo=42 bar=7\n", "42:foo 7:bar\n", ere);
        assert_fast_matches_vm(kv, "x=1 y=22 z=333", ere);
        assert_fast_eq(
            "s/\\([a-z]\\+\\)=\\([0-9]\\+\\)/\\2:\\1/g",
            "foo=42 bar=7\n",
            "42:foo 7:bar\n",
            bre,
        );
        assert_fast_eq(plain, "abc=123 x=9\n", "X X\n", ere);
        assert_sed(nth, "a=1 b=2 c=3\n", "a=1 2:b c=3\n", ere);
        let (_, vm_nthg, h_nthg) = run_fast_pair(nthg, b"a=1 b=2 c=3\n", ere);
        assert!(!h_nthg);
        assert_eq!(vm_nthg, b"a=1 2:b 3:c\n");
        assert_sed("s/(a|ab)/X/g", "aab\nabab\n", "XX\nXX\n", ere);
        assert_fast_eq(kv_case, "Foo=42 Bar=7\n", "42:foo 7:bar\n", ere);
        assert_fast_matches_vm(kv_case, "Ab=1\nCd=2", ere);
        assert_fast_eq(
            kv,
            format!("{a63}=12345{b60}\n"),
            format!("12345:{a63}{b60}\n"),
            ere,
        );

        assert_fast_eq(
            digits,
            format!("{a63}12345{b60}\n"),
            format!("{a63}N{b60}\n"),
            ere,
        );
        assert_fast_eq(digits, format!("{a70}999"), format!("{a70}N"), ere);
        assert_sed(digits, "abc123\n", "abcN\n", ere);
        assert_fast_eq(
            lower,
            format!("{z60}12{q60}{z10}\n"),
            format!("{z60}12W{z10}\n"),
            ere,
        );
        assert_fast_eq(
            star,
            format!("{a63}12345{b60}\n"),
            format!("{a63}N{b60}\n"),
            ere,
        );

        assert_fast_eq(head, "a\nb\n", "[LOG] a\n[LOG] b\n", bre);
        assert_fast_eq(tail, "a\nb\n", "a!\nb!\n", bre);
        assert_fast_eq("s/^/[LOG] /", "a\nb\n", "[LOG] a\n[LOG] b\n", bre);
        assert_fast_eq("s/$/!/", "a\nb\n", "a!\nb!\n", bre);
        assert_fast_matches_vm(head, "no newline here", bre);

        assert_fast_eq(
            "s/foo/bar/g;/DEBUG/d;s/^/[LOG] /",
            "foo\nDEBUG x\nbar\n",
            "[LOG] bar\n[LOG] bar\n",
            bre,
        );
        assert_fast_eq(
            "s/foo/bar/g;/DEBUG/d;s/^/[LOG] /",
            "foo\nDEBUG x\nbar",
            "[LOG] bar\n[LOG] bar",
            bre,
        );
        assert_fast_eq(
            "s/foo/bar/g;/DEBUG/d;s/$/!/",
            "foo\nDEBUG x\nbar\n",
            "bar!\nbar!\n",
            bre,
        );
    }
}

#[test]
fn fast_paths_e3_and_f_handle_addressed_substitution_and_pair_joining_in_gnu_and_posix_modes() {
    let bre = cfg();
    let bre_posix = Cfg {
        posix: true,
        ..cfg()
    };
    let nul_bre = Cfg { sep: 0, ..cfg() };
    let join_sp = "N;s/\\n/ /";
    assert!(matches!(plan_of(join_sp, bre), Some(Plan::PairJoin(_))));
    assert!(matches!(
        plan_of("N;s/\\n/,/g", bre),
        Some(Plan::PairJoin(_))
    ));

    let e3_in = "foo aaa bar\nplain aaa bar\nFOO BAR\n123 abcdef\nf abcdef\nfoo tail";
    {
        let _world = world::enter();
        assert_fast_eq(join_sp, "1\n2\n3\n4\n", "1 2\n3 4\n", bre);
        assert_fast_eq("N;s/\\n/,/g", "a\nb\nc\nd\n", "a,b\nc,d\n", bre);
        assert_fast_eq(join_sp, "1\n2\n3\n4\n5\n", "1 2\n3 4\n5\n", bre);
        assert_fast_eq(join_sp, "1\n2\n3", "1 2\n3", bre);
        assert_fast_eq(join_sp, "1\n", "1\n", bre);
        assert_fast_eq(join_sp, b"1\n", b"", bre_posix);
        assert_fast_eq(join_sp, "1\n2\n3\n4\n5\n", "1 2\n3 4\n", bre_posix);
        assert_fast_eq(join_sp, "1\n2\n3", "1 2\n", bre_posix);
        assert_fast_eq(join_sp, b"", b"", bre);

        for &(mode, script) in E3_SCRIPTS {
            let cfg = mode_cfg(mode);
            assert!(matches!(
                plan_of(script, cfg),
                Some(Plan::AddressedSubst { .. })
            ));
            assert_fast_matches_vm(script, e3_in, cfg);
        }
        assert_fast_eq("/needle/s/a/X/g", "aaa\nbbb\n", "aaa\nbbb\n", bre);
        assert_fast_eq("/foo/s/foo/BAR/", "foo", "BAR", bre);
        let z_want = nul_records(&["foo XX", "bar aa"]);
        assert_fast_eq(
            "/foo/s/a/X/g",
            nul_records(&["foo aa", "bar aa"]),
            z_want,
            nul_bre,
        );
    }
}

#[test]
fn fast_paths_cover_non_global_literals_icase_prefix_filters_identity_ranges_trim_and_translit() {
    let bre = cfg();
    let quiet = Cfg {
        quiet: true,
        ..cfg()
    };
    let ere = Cfg {
        dialect: Dialect::Ere,
        ..cfg()
    };
    let pad80 = keep("x".repeat(80));
    let gap400 = keep("a".repeat(400));
    let k40 = keep("k".repeat(40));
    let v40 = keep("9".repeat(40));

    assert_eq!(icase_find_from(b"x\xc0Y\xe0z A\xe0Z", 0, b"a\xe0z"), 6);
    assert_eq!(icase_find_from(b"x\xc0Y A\xc0Z", 0, b"a\xe0z"), 7);
    assert_eq!(icase_find_from(b"x\xc0y\xe0z", 0, b"\xe0"), 3);

    assert!(matches!(
        plan_of("", bre),
        Some(Plan::Identity { twice: false })
    ));
    assert!(matches!(
        plan_of("p", quiet),
        Some(Plan::Identity { twice: false })
    ));
    assert!(matches!(
        plan_of("p", bre),
        Some(Plan::Identity { twice: true })
    ));
    assert!(matches!(
        plan_of("/ERR/!p", quiet),
        Some(Plan::Filter { keep: false, .. })
    ));
    assert!(matches!(
        plan_of("/S/,/E/d", bre),
        Some(Plan::Range { keep: false, .. })
    ));
    assert!(matches!(
        plan_of("/S/,/E/p", quiet),
        Some(Plan::Range { keep: true, .. })
    ));
    assert!(matches!(
        plan_of("/S/,/E/!p", quiet),
        Some(Plan::Range { keep: false, .. })
    ));

    {
        let _world = world::enter();
        for &s in FAST_NONGLOBAL_LITS {
            assert!(matches!(plan_of(s, bre), Some(Plan::Subst(_))));
            assert_fast_matches_vm(s, "foo foo foo\nnone\nfoo", bre);
            assert_fast_matches_vm(s, "", bre);
        }
        for &s in FAST_ICASE_LITS {
            assert!(matches!(plan_of(s, bre), Some(Plan::Subst(_))));
            assert_fast_matches_vm(s, "FOO foo FoO aBcDeFgHiJ _[A _{a \x7f[A\n", bre);
            assert_fast_matches_vm(s, "x", bre);
        }

        let p_in =
            &format!("#first\n\n#{pad80}\n#foo hit\n#foo{pad80}\ninline #keep\nno_nl #no\n#tail");
        for s in ["/^#/d", "/^#foo/d", "/^^/d", "/^*/d", "/^#first$/d"] {
            assert_fast_matches_vm(s, p_in, bre);
            assert_fast_matches_vm(s, "", bre);
        }
        for s in ["/^#/p", "/^#foo/p"] {
            assert_fast_matches_vm(s, p_in, quiet)
        }

        assert_fast_matches_vm(
            "s/alpha/ERROR/\n/ERROR/d",
            "keep\nalpha line\nalpha alpha\nERROR raw\nend",
            bre,
        );
        assert_fast_matches_vm(
            "s/alpha/omega/\n/ERROR/d",
            "no match here\nonly alpha twice alpha\nERROR and alpha\nERROR",
            bre,
        );
        assert_fast_matches_vm("s/alpha/omega/\n/ERROR/d", "plain1\nplain2", bre);

        assert_fast_matches_vm("s/[0-9]+/NUM/g", format!("12 {gap400} 345 {gap400} 6"), ere);
        assert_fast_matches_vm("s/foo/X/g", format!("foo {gap400} foo {gap400} foo"), bre);
        let piv_in = &format!("a=1 {k40}={v40} status=ok {pad80}z=7 b=22");
        assert_fast_matches_vm("s/([a-z]+)=([0-9]+)/\\2:\\1/g", piv_in, ere);
        assert_fast_matches_vm("s/([a-z]+)=([0-9]+)/\\1=\\2/g", piv_in, ere);

        let id_inputs = [
            "",
            "a",
            "a\nb\n",
            "a\nb",
            "\n\n",
            &format!("{pad80}\ntail"),
            &format!("head\n{pad80}"),
        ];
        for inp in id_inputs {
            assert_fast_matches_vm("", inp, bre);
            assert_fast_matches_vm("p", inp, quiet);
            assert_fast_matches_vm("p", inp, bre);
        }
        assert_sed("p", "a\nb", "a\na\nb\nb", bre);

        let rin = "a\nS and E\nmid\nE\nb\nS open\nlast";
        for s in ["/S/,/E/d", "/S/,/E/!d", "/s/,/e/Id", "/S/,/S/d"] {
            assert_fast_matches_vm(s, rin, bre);
            assert_fast_matches_vm(s, "no match", bre);
        }
        for s in ["/S/,/E/p", "/S/,/E/!p", "/err/!p", "/err/Ip", "/err/I!p"] {
            assert_fast_matches_vm(s, rin, quiet);
            assert_fast_matches_vm(s, "err\nERR\nok\nErR", quiet);
        }

        let tin = &format!("  \ta\n\n   \n{pad80}  \t\n  {pad80}\nend  ");
        for &s in FAST_TRIM_SCRIPTS {
            assert!(matches!(plan_of(s, bre), Some(Plan::Subst(_))));
            assert_fast_matches_vm(s, tin, bre);
            assert_fast_matches_vm(s, "   ", bre);
        }

        let cin = &format!("12 abc 345 {pad80} 9 0");
        for s in [
            "s/[0-9]\\+/[&]/g",
            "s/\\([0-9]\\+\\)/\\1x/g",
            "s/\\([0-9]\\+\\)/\\0!/g",
            "s/ /--/g",
            "s/ //g",
        ] {
            assert_fast_matches_vm(s, cin, bre);
        }
        assert_sed("s/\\([0-9]\\+\\)/(\\1)/", "12 34", "(12) 34", bre);
        for s in [
            "s/([0-9]+)/<\\1>/g",
            "s/([0-9]+)/&x/g",
            "s/([0-9]+)|([a-z]+)/X/g",
            "s/([0-9]+)/\\1\\1/g",
        ] {
            assert_fast_matches_vm(s, cin, ere);
        }

        let big_tr = keep("aAbBcCeEiIoOuUzZ 0123 ".repeat(30));
        for &s in FAST_TRANSLIT_SCRIPTS {
            assert_fast_matches_vm(s, big_tr, bre)
        }

        for s in [
            "s/a/b/g\n/skip/d",
            "s/foo/bar/g\n/skip/d",
            "s/foo//g\n/bar/d",
            "s/a/skip/g\n/skip/d",
        ] {
            assert_fast_matches_vm(s, "foo skip\naaa\nfoo bar\nkeep", bre);
        }
        assert_fast_matches_vm("s/a/a/g\n/x/d", "aaa\n", bre);
        assert_fast_matches_vm("s/a//g\n/x/d", "aaa\n", bre);
        assert_fast_matches_vm(
            "s/svc-([0-9]+)/S\\1/\n1,2s/INFO/OK/\n/DEBUG/d",
            "INFO svc-12\nDEBUG svc-9\nINFO svc-3\nWARN svc-x svc-44",
            ere,
        );
        assert_fast_matches_vm("3,1s/a/b/\n/z/d", "a\na\na\na\n", bre);
    }
}

#[test]
fn find_literal_icase_folds_ascii_case_with_exact_edge_boundary_and_non_ascii_behavior() {
    let hay = b"Abc DEF ghi";
    let cases: [(&[u8], usize, &[u8], usize); 48] = [
        (hay, 0, b"", 0),
        (hay, 5, b"", 5),
        (hay, 99, b"", 99),
        (hay, 12, b"a", 12),
        (hay, 99, b"a", 12),
        (hay, 10, b"hi", 12),
        (hay, 11, b"a", 12),
        (hay, 0, b"Abc DEF ghi!", 12),
        (hay, 0, b"a", 0),
        (hay, 0, b"A", 0),
        (hay, 1, b"a", 12),
        (hay, 0, b"d", 4),
        (hay, 0, b"D", 4),
        (hay, 5, b"d", 12),
        (hay, 0, b"i", 10),
        (hay, 0, b" ", 3),
        (hay, 4, b" ", 7),
        (hay, 8, b" ", 12),
        (b"x-z", 0, b"-", 1),
        (b"x_z", 0, b"-", 4),
        (b"x{z", 0, b"[", 4),
        (hay, 0, b"aBc", 0),
        (hay, 0, b"dEf", 4),
        (hay, 0, b"gHi", 8),
        (hay, 0, b"abc", 0),
        (hay, 0, b"bcD", 12),
        (hay, 0, b"ghiX", 12),
        (hay, 0, b"dE", 4),
        (hay, 0, b"dF", 12),
        (hay, 0, b"dG", 12),
        (b"tail HeLLo", 0, b"hello", 5),
        (b"tail HeLLo", 0, b"HELLO", 5),
        (b"tail HeLLo", 6, b"hello", 11),
        (b"xx_AbC_abC", 0, b"_abc", 2),
        (b"xx_AbC_abC", 3, b"_abc", 6),
        (b"abxdabcd", 0, b"abcd", 4),
        (b"ABxDaBcD", 0, b"abcd", 4),
        (b"x\xc0Y\xe0z", 0, b"\xc0", 1),
        (b"x\xc0Y\xe0z", 2, b"\xe0", 3),
        (b"x\xc0Y\xe0z", 0, b"\xe0", 3),
        (b"x\xe0z", 0, b"\xc0", 4),
        (b"x\xc0z", 0, b"\xe0", 4),
        (b"A\xe0Z", 0, b"a\xe0z", 0),
        (b"A\xe0Z", 0, b"a\xc0z", 4),
        (b"xA\xe0", 0, b"a\xe0", 1),
        (b"xA\xe0", 0, b"a\xc0", 4),
        (b"x\xc0Ab", 0, b"\xc0aB", 1),
        (b"x\xc0Ab", 0, b"\xe0ab", 5),
    ];
    for (src, from, needle, want) in cases {
        assert_eq!(find_literal_icase(src, from, needle), want);
    }

    let prefix = [&[b'a'; 70][..], b"XABc"].concat();
    assert_eq!(find_literal_icase(&prefix, 0, b"abc"), 71);
    assert_eq!(find_literal_icase(&prefix, 72, b"abc"), 75);

    let hi_first = make_decoy_buf((5, b"AqC"), (72, b"aBc"));
    assert_eq!(find_literal_icase(&hi_first, 0, b"abc"), 72);
    assert_eq!(find_literal_icase(&hi_first, 73, b"abc"), 97);
    let lo_first = make_decoy_buf((17, b"aZC"), (79, b"AbC"));
    assert_eq!(find_literal_icase(&lo_first, 0, b"abc"), 79);
    assert_eq!(find_literal_icase(&lo_first, 18, b"abc"), 79);
    assert_eq!(find_literal_icase(&lo_first, 80, b"abc"), 97);
    let ord_buf = make_decoy_buf((20, b"AbC"), (70, b"aBc"));
    assert_eq!(find_literal_icase(&ord_buf, 0, b"abc"), 20);
    assert_eq!(find_literal_icase(&ord_buf, 21, b"abc"), 70);
}
