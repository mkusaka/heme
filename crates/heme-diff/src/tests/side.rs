//! `apps/bdiff/side_tests.blood`.
#[allow(unused_imports)]
use crate::tests_bdiff::*;
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum TabMode {
    Expand,
    Keep,
}

pub(crate) fn col_eq(line: &[u8], width: u64, tabs: TabMode, want_drawn: u64, want: &[u8]) -> bool {
    let mut buf = Bytes::new();
    let expand = matches!(tabs, TabMode::Expand);
    let layout = Columns {
        width,
        mark: width + 1,
        right: width + 3,
        expand,
        color: false,
    };
    column(&mut buf, line, 0, layout) == want_drawn && &buf == want
}

#[test]
fn columns_measure_utf_8_display_width_keep_alignment_and_clip_wide_lines() {
    rt::testing::check(|| {
        let e_acute = "\u{00E9}";
        let cjk = "\u{65E5}\u{672C}\u{8A9E}";
        let old_text = rt::text(&[&e_acute, &"\n", &cjk, &"\nplain\n"]);
        let new_text = rt::text(&[&e_acute, &"\n", &cjk, &"\nedited\n"]);
        let r1 = rt::text(&[&e_acute, &"                     ", &e_acute, &"\n"]);
        let r2 = rt::text(&[&cjk, &"                ", &cjk, &"\n"]);
        let r3 = "plain              |  edited\n";
        assert_eq!(
            &*rendered(
                old_text.as_bytes(),
                new_text.as_bytes(),
                &vec![Str::lit("-y"), Str::lit("-t"), Str::lit("-W40")]
            )?,
            &*rt::text(&[&r1, &r2, &r3])
        );
        // -W40 with -t gives width 18 and right column 22, fitting 9 two-cell chars per side.
        let long = rt::text(&[&rt::text::repeat(cjk, 20), &"\n"]);
        let out = rendered(
            long.as_bytes(),
            long.as_bytes(),
            &vec![Str::lit("-y"), Str::lit("-t"), Str::lit("-W40")],
        )?;
        assert_eq!(rt::text::str_width(&out), 40);
        let nine = rt::text(&[&cjk, &cjk, &cjk]);
        assert_eq!(&*out, &*rt::text(&[&nine, &"    ", &nine, &"\n"]));
        // -W14 with -t gives width 5 and right column 9; the third two-cell char is clipped whole.
        let two = "\u{65E5}\u{672C}";
        assert_eq!(
            &*rendered(
                rt::text(&[&cjk, &"\n"]).as_bytes(),
                rt::text(&[&cjk, &"\n"]).as_bytes(),
                &vec![Str::lit("-y"), Str::lit("-t"), Str::lit("-W14")]
            )?,
            &*rt::text(&[&two, &"     ", &two, &"\n"])
        );
        // Without -t, -W40 gives right column 24; 8 cells of CJK + ASCII reach stop 8 (2 tabs).
        let eight = rt::text(&[&cjk, &"ab"]);
        assert_eq!(
            &*rendered(
                rt::text(&[&eight, &"\n"]).as_bytes(),
                rt::text(&[&eight, &"\n"]).as_bytes(),
                &vec![Str::lit("-y"), Str::lit("-W40")]
            )?,
            &*rt::text(&[&eight, &"\t\t", &eight, &"\n"])
        );
        // Differing clipped wide lines align the gutter when drawn < width (with and without -t).
        // -W14 with -t: width 5, mark 6, right 9; left draws 4 cells, leaving 2 spaces before '|'.
        assert_eq!(
            &*rendered(
                rt::text(&[&cjk, &"\n"]).as_bytes(),
                b"x\n",
                &vec![Str::lit("-y"), Str::lit("-t"), Str::lit("-W14")]
            )?,
            &*rt::text(&[&two, &"  |  x\n"])
        );
        // -W20 without -t: step 8, width 5, mark 6, right 8; left draws 4 cells, 2 spaces to '|'.
        assert_eq!(
            &*rendered(
                rt::text(&[&cjk, &"\n"]).as_bytes(),
                b"x\n",
                &vec![Str::lit("-y"), Str::lit("-W20")]
            )?,
            &*rt::text(&[&two, &"  |\tx\n"])
        );
        Ok(())
    });
}

#[test]
fn column_clips_combining_marks_grapheme_clusters_c1_controls_and_raw_invalid_utf_8() {
    rt::testing::check(|| {
        // Combining marks attach to their base without advancing width and drop with a clipped base.
        assert!(col_eq(
            "e\u{0301}x\n".as_bytes(),
            5,
            TabMode::Expand,
            2,
            "e\u{0301}x".as_bytes()
        ));
        assert!(col_eq(
            "abc\u{0301}def\n".as_bytes(),
            3,
            TabMode::Expand,
            3,
            "abc\u{0301}".as_bytes()
        ));
        assert!(col_eq(
            "abcd\u{0301}ef\n".as_bytes(),
            3,
            TabMode::Expand,
            3,
            b"abc"
        ));
        // Zero-width column suppresses printable, wide, combining, and invalid bytes.
        assert!(col_eq(
            "\u{65E5}\u{0301}\n".as_bytes(),
            0,
            TabMode::Expand,
            0,
            b""
        ));
        assert!(col_eq(b"\xff\n", 0, TabMode::Expand, 0, b""));
        // Unprinted tab at the clip boundary does not attach a trailing combining mark.
        assert!(col_eq(
            "a\t\u{0301}\n".as_bytes(),
            8,
            TabMode::Keep,
            1,
            b"a"
        ));
        // Wide emoji grapheme clusters (VS16, flag pair, ZWJ) stay atomic and clip when 1 cell fits.
        let heart = "\u{2764}\u{FE0F}";
        let flag = "\u{1F1FA}\u{1F1F8}";
        let fam = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        assert!(col_eq(
            rt::text(&[&"ab", &heart, &"z\n"]).as_bytes(),
            4,
            TabMode::Expand,
            4,
            rt::text(&[&"ab", &heart]).as_bytes()
        ));
        assert!(col_eq(
            rt::text(&[&"ab", &heart, &"z\n"]).as_bytes(),
            3,
            TabMode::Expand,
            2,
            b"ab"
        ));
        assert!(col_eq(
            rt::text(&[&"a", &flag, &"\n"]).as_bytes(),
            3,
            TabMode::Expand,
            3,
            rt::text(&[&"a", &flag]).as_bytes()
        ));
        assert!(col_eq(
            rt::text(&[&"ab", &flag, &"\n"]).as_bytes(),
            3,
            TabMode::Expand,
            2,
            b"ab"
        ));
        assert!(col_eq(
            rt::text(&[&"a", &fam, &"\n"]).as_bytes(),
            2,
            TabMode::Expand,
            1,
            b"a"
        ));
        // C1 control U+0085 takes zero cells; raw malformed UTF-8 stays intact at one cell per byte.
        assert!(col_eq(
            "\u{65E5}\u{0085}x\n".as_bytes(),
            5,
            TabMode::Expand,
            3,
            "\u{65E5}\u{0085}x".as_bytes()
        ));
        assert!(col_eq(b"a\xffb\n", 5, TabMode::Expand, 3, b"a\xffb"));
        assert!(col_eq(
            b"\xff\xff\xff\xff\xff\n",
            3,
            TabMode::Expand,
            3,
            b"\xff\xff\xff"
        ));
        // Combining mark on a wide char, standalone combining mark, tab after wide char, and CR reset.
        assert!(col_eq(
            "\u{65E5}\u{0301}x\n".as_bytes(),
            3,
            TabMode::Expand,
            3,
            "\u{65E5}\u{0301}x".as_bytes()
        ));
        assert!(col_eq(
            "\u{0301}\n".as_bytes(),
            3,
            TabMode::Expand,
            0,
            "\u{0301}".as_bytes()
        ));
        assert!(col_eq("\u{0301}\n".as_bytes(), 0, TabMode::Expand, 0, b""));
        assert!(col_eq(
            "\u{65E5}\tx\n".as_bytes(),
            10,
            TabMode::Expand,
            9,
            "\u{65E5}      x".as_bytes()
        ));
        assert!(col_eq(
            "\u{65E5}\ra\n".as_bytes(),
            5,
            TabMode::Expand,
            1,
            "\u{65E5}\ra".as_bytes()
        ));
        // Standalone zero-width/C1 clusters and combining marks after dropped controls clip at limit.
        assert!(col_eq(
            "abc\x00\u{0301}\n".as_bytes(),
            3,
            TabMode::Expand,
            3,
            b"abc"
        ));
        assert!(col_eq(
            "abc\u{200B}def\n".as_bytes(),
            3,
            TabMode::Expand,
            3,
            b"abc"
        ));
        assert!(col_eq(
            "abc\u{0085}def\n".as_bytes(),
            3,
            TabMode::Expand,
            3,
            b"abc"
        ));
        assert!(col_eq(
            "a\t\u{0301}\n".as_bytes(),
            8,
            TabMode::Expand,
            8,
            b"a       "
        ));
        // Truncated, overlong, and malformed + combining UTF-8 count one cell per invalid byte.
        assert!(col_eq(b"\xe2\x82\n", 5, TabMode::Expand, 2, b"\xe2\x82"));
        assert!(col_eq(
            b"\xf0\x9f\x98\n",
            2,
            TabMode::Expand,
            2,
            b"\xf0\x9f"
        ));
        assert!(col_eq(b"\xc0\xaf\n", 5, TabMode::Expand, 2, b"\xc0\xaf"));
        assert!(col_eq(
            b"\xff\xcc\x81\n",
            5,
            TabMode::Expand,
            1,
            b"\xff\xcc\x81"
        ));
        // Wide char + combining mark clipped with 1 cell left, ASCII-base keycap, and DEL.
        assert!(col_eq(
            "a\u{65E5}\u{0301}\n".as_bytes(),
            2,
            TabMode::Expand,
            1,
            b"a"
        ));
        let keycap = "#\u{FE0F}\u{20E3}";
        assert!(col_eq(
            rt::text(&[&keycap, &"z\n"]).as_bytes(),
            3,
            TabMode::Expand,
            3,
            rt::text(&[&keycap, &"z"]).as_bytes()
        ));
        assert!(col_eq(
            rt::text(&[&"a", &keycap, &"\n"]).as_bytes(),
            2,
            TabMode::Expand,
            1,
            b"a"
        ));
        assert!(col_eq(
            "a\x7f\u{65E5}\n".as_bytes(),
            3,
            TabMode::Expand,
            3,
            "a\x7f\u{65E5}".as_bytes()
        ));
        // Backspace after wide char, combining mark, clipped wide char, and clipped wide + C0 control.
        assert!(col_eq(
            "\u{65E5}\x08x\n".as_bytes(),
            5,
            TabMode::Expand,
            2,
            "\u{65E5}\x08x".as_bytes()
        ));
        assert!(col_eq(
            "e\u{0301}\x08x\n".as_bytes(),
            5,
            TabMode::Expand,
            1,
            "e\u{0301}\x08x".as_bytes()
        ));
        assert!(col_eq(
            "ab\u{65E5}\x08\x08c\n".as_bytes(),
            3,
            TabMode::Expand,
            3,
            b"abc"
        ));
        assert!(col_eq(
            "ab\u{65E5}\x08\x07\n".as_bytes(),
            3,
            TabMode::Expand,
            2,
            b"ab"
        ));
        Ok(())
    });
}
