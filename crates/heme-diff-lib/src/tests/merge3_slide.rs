//! `pkg/diff/merge3_slide_tests.blood`.
#[allow(unused_imports)]
use crate::tests_compare::*;
#[allow(unused_imports)]
use crate::tests_diff::*;
#[allow(unused_imports)]
use crate::tests_differ::*;
#[allow(unused_imports)]
use crate::tests_ffi::*;
#[allow(unused_imports)]
use crate::tests_merge3::*;
#[allow(unused_imports)]
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_patch_crlf::*;
use crate::*;

#[test]
fn t_3_way_shared_trailing_insertion_with_a_leading_edit_on_one_side_is_kept_once() {
    rt::testing::check(|| {
        let base = "fn one() {\n}\n";
        let ours = "fn one() {\n}\nfn two() {\n}\n";
        let theirs = "// notes\nfn one() {\n}\nfn two() {\n}\n";
        let out = merge_lines_3way(
            base.as_bytes(),
            ours.as_bytes(),
            theirs.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 0);
        assert!(&out.bytes == theirs.as_bytes());
        let mirror = merge_lines_3way(
            base.as_bytes(),
            theirs.as_bytes(),
            ours.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(mirror.conflicts, 0);
        assert!(&mirror.bytes == theirs.as_bytes());
        Ok(())
    });
}

#[test]
fn t_3_way_shared_deletion_from_a_run_of_blank_lines_removes_only_one_line() {
    rt::testing::check(|| {
        let base = "a\n\n\n\nb\n";
        let ours = "a\n\n\nb\n";
        let theirs = "// notes\na\n\n\nb\n";
        let out = merge_lines_3way(
            base.as_bytes(),
            ours.as_bytes(),
            theirs.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 0);
        assert!(&out.bytes == theirs.as_bytes());
        let mirror = merge_lines_3way(
            base.as_bytes(),
            theirs.as_bytes(),
            ours.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(mirror.conflicts, 0);
        assert!(&mirror.bytes == theirs.as_bytes());
        Ok(())
    });
}

#[test]
fn t_3_way_diverging_insertions_sharing_a_closing_brace_report_a_conflict() {
    rt::testing::check(|| {
        let base = "fn one() {\n}\n";
        let ours = "fn one() {\n}\nfn two() {\n}\n";
        let theirs = "// notes\nfn one() {\n}\nfn three() {\n}\n";
        let labels = Merge3Options {
            ours_label: Str::lit("ours"),
            theirs_label: Str::lit("theirs"),
            marker_size: 7,
            style: ConflictStyle::Merge,
            base_label: Str::new(),
            union_lists: false,
            eol: Str::new(),
        };
        let out = merge_lines_3way(base.as_bytes(), ours.as_bytes(), theirs.as_bytes(), &labels);
        let mut want = Str::lit("// notes\nfn one() {\n}\n<<<<<<< ours\nfn two() {\n}\n=======\n");
        want.push_str("fn three() {\n}\n>>>>>>> theirs\n");
        assert_eq!(out.conflicts, 1);
        assert!(&out.bytes == want.as_bytes());
        let mirror = merge_lines_3way(base.as_bytes(), theirs.as_bytes(), ours.as_bytes(), &labels);
        let mut want_mirror =
            Str::lit("// notes\nfn one() {\n}\n<<<<<<< ours\nfn three() {\n}\n=======\n");
        want_mirror.push_str("fn two() {\n}\n>>>>>>> theirs\n");
        assert_eq!(mirror.conflicts, 1);
        assert!(&mirror.bytes == want_mirror.as_bytes());
        let zdiff3 = Merge3Options {
            style: ConflictStyle::Zdiff3,
            base_label: Str::lit("base"),
            ours_label: Str::lit("ours"),
            theirs_label: Str::lit("theirs"),
            marker_size: 7,
            union_lists: false,
            eol: Str::new(),
        };
        let zout = merge_lines_3way(base.as_bytes(), ours.as_bytes(), theirs.as_bytes(), &zdiff3);
        let mut want_z =
            Str::lit("// notes\nfn one() {\n}\n<<<<<<< ours\nfn two() {\n||||||| base\n=======\n");
        want_z.push_str("fn three() {\n>>>>>>> theirs\n}\n");
        assert_eq!(zout.conflicts, 1);
        assert!(&zout.bytes == want_z.as_bytes());
        Ok(())
    });
}

#[test]
fn t_3_way_shared_css_rule_insertion_across_repeated_braces_and_blanks_is_not_duplicated() {
    rt::testing::check(|| {
        let base = ".a {\n  color: red;\n}\n\n.b {\n  color: blue;\n}\n";
        let ours =
            ".a {\n  color: red;\n}\n\n.b {\n  color: blue;\n}\n\n.c {\n  color: green;\n}\n";
        let mut theirs = Str::lit("/* hdr */\n");
        theirs.push_str(ours);
        let out = merge_lines_3way(
            base.as_bytes(),
            ours.as_bytes(),
            theirs.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 0);
        assert!(&out.bytes == theirs.as_bytes());
        let mirror = merge_lines_3way(
            base.as_bytes(),
            theirs.as_bytes(),
            ours.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(mirror.conflicts, 0);
        assert!(&mirror.bytes == theirs.as_bytes());
        let ours_mid =
            ".a {\n  color: red;\n}\n\n.c {\n  color: green;\n}\n\n.b {\n  color: blue;\n}\n";
        let mut theirs_mid = Str::lit("/* hdr */\n");
        theirs_mid.push_str(ours_mid);
        let out_mid = merge_lines_3way(
            base.as_bytes(),
            ours_mid.as_bytes(),
            theirs_mid.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(out_mid.conflicts, 0);
        assert!(&out_mid.bytes == theirs_mid.as_bytes());
        Ok(())
    });
}

#[test]
fn t_3_way_shared_insertion_with_crlf_and_without_a_trailing_newline_stays_aligned() {
    rt::testing::check(|| {
        let base_crlf = "fn one() {\r\n}\r\n";
        let ours_crlf = "fn one() {\r\n}\r\nfn two() {\r\n}\r\n";
        let theirs_crlf = "// notes\r\nfn one() {\r\n}\r\nfn two() {\r\n}\r\n";
        let out_crlf = merge_lines_3way(
            base_crlf.as_bytes(),
            ours_crlf.as_bytes(),
            theirs_crlf.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(out_crlf.conflicts, 0);
        assert!(&out_crlf.bytes == theirs_crlf.as_bytes());
        let base_bare = "a\n\n\n\nb";
        let ours_bare = "a\n\n\nb";
        let theirs_bare = "// notes\na\n\n\nb";
        let out_bare = merge_lines_3way(
            base_bare.as_bytes(),
            ours_bare.as_bytes(),
            theirs_bare.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(out_bare.conflicts, 0);
        assert!(&out_bare.bytes == theirs_bare.as_bytes());
        Ok(())
    });
}

#[test]
fn t_3_way_trailing_pure_edit_slides_into_the_shared_suffix_to_avoid_a_false_conflict() {
    rt::testing::check(|| {
        let del = merge_lines_3way(
            b"a\nm\nb\nx\nx\n",
            b"X\nm\nb\nx\n",
            b"a\nm\nY\nx\nx\n",
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(del.conflicts, 0);
        assert!(&del.bytes == b"X\nm\nY\nx\n");
        let del_m = merge_lines_3way(
            b"a\nm\nb\nx\nx\n",
            b"a\nm\nY\nx\nx\n",
            b"X\nm\nb\nx\n",
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(del_m.conflicts, 0);
        assert!(&del_m.bytes == b"X\nm\nY\nx\n");
        let ins = merge_lines_3way(
            b"a\nm\nb\nx\nx\n",
            b"X\nm\nb\nx\nx\nx\n",
            b"a\nm\nY\nx\nx\n",
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(ins.conflicts, 0);
        assert!(&ins.bytes == b"X\nm\nY\nx\nx\nx\n");
        let both = merge_lines_3way(
            b"a\nm\nx\nx\n",
            b"X\nm\nx\nx\nx\n",
            b"a\nm\ny\nx\nx\n",
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(both.conflicts, 0);
        assert!(&both.bytes == b"X\nm\ny\nx\nx\nx\n");
        Ok(())
    });
}

#[test]
fn t_3_way_shared_deletion_aligns_when_both_sides_also_edit_opposite_ends() {
    rt::testing::check(|| {
        let base = "h\nm\na\n\n\n\nb\nt\n";
        let ours = "H\nm\na\n\n\nb\nt\n";
        let theirs = "h\nm\na\n\n\nb\nT\n";
        let want = "H\nm\na\n\n\nb\nT\n";
        let out = merge_lines_3way(
            base.as_bytes(),
            ours.as_bytes(),
            theirs.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 0);
        assert!(&out.bytes == want.as_bytes());
        let mirror = merge_lines_3way(
            base.as_bytes(),
            theirs.as_bytes(),
            ours.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(mirror.conflicts, 0);
        assert!(&mirror.bytes == want.as_bytes());
        Ok(())
    });
}

#[test]
fn t_3_way_unequal_multiline_tail_slides_preserve_the_remaining_bare_suffix() {
    rt::testing::check(|| {
        let base = "a\nm\nb\ns\nx\ny\nx\nz";
        let ours = "A\nm\nb\ns\nx\ny\nx\ny\nx\nz";
        let theirs = "a\nm\nB\ns\nx\ny\nq\nx\ny\nx\nz";
        let want = "A\nm\nB\ns\nx\ny\nq\nx\ny\nx\ny\nx\nz";
        let out = merge_lines_3way(
            base.as_bytes(),
            ours.as_bytes(),
            theirs.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 0);
        assert!(&out.bytes == want.as_bytes());
        let mirror = merge_lines_3way(
            base.as_bytes(),
            theirs.as_bytes(),
            ours.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(mirror.conflicts, 0);
        assert!(&mirror.bytes == want.as_bytes());
        Ok(())
    });
}

#[test]
fn t_3_way_pinned_single_line_replacement_and_pure_edit_stay_disjoint_at_opposite_ends() {
    rt::testing::check(|| {
        let rep = merge_lines_3way(
            b"x\nx\nx\nz\n",
            b"y\nx\nx\nz\n",
            b"x\nx\nx\nZ\n",
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(rep.conflicts, 0);
        assert!(&rep.bytes == b"y\nx\nx\nZ\n");
        let del = merge_lines_3way(
            b"a\nx\nx\nz\n",
            b"x\nx\nz\n",
            b"a\nx\nx\nZ\n",
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(del.conflicts, 0);
        assert!(&del.bytes == b"x\nx\nZ\n");
        let ins = merge_lines_3way(
            b"a\nx\nz\n",
            b"q\na\nx\nz\n",
            b"a\nx\nZ\n",
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(ins.conflicts, 0);
        assert!(&ins.bytes == b"q\na\nx\nZ\n");
        Ok(())
    });
}
