//! `pkg/diff/merge3_tests.blood`.
#[allow(unused_imports)]
use crate::tests_compare::*;
#[allow(unused_imports)]
use crate::tests_diff::*;
#[allow(unused_imports)]
use crate::tests_differ::*;
#[allow(unused_imports)]
use crate::tests_ffi::*;
#[allow(unused_imports)]
use crate::tests_merge3_slide::*;
#[allow(unused_imports)]
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_patch_crlf::*;
use crate::*;

/// A merge that must come out clean and byte-exact.
pub(crate) fn clean(base: &str, ours: &str, theirs: &str, want: &str) -> bool {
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
    out.conflicts == 0 && &out.bytes == want.as_bytes()
}

/// A merge that yields one conflict matching `want` byte-for-byte.
pub(crate) fn marked(
    base: &str,
    ours: &str,
    theirs: &str,
    opts: &Merge3Options,
    want: &str,
) -> bool {
    let out = merge_lines_3way(base.as_bytes(), ours.as_bytes(), theirs.as_bytes(), opts);
    out.conflicts == 1 && &out.bytes == want.as_bytes()
}

/// The markers one conflict hunk carries, for a given width.
pub(crate) fn markers(width: u64, style: ConflictStyle) -> Str {
    let mut b: Bytes = Bytes::new();
    let mut k: u64 = 0;
    while k < width {
        rt::push_byte(&mut b, b'<');
        k += 1;
    }
    let _ = style;
    bytes_to_str(&b).unwrap_or_default()
}

#[test]
fn t_3_way_edits_at_opposite_ends_of_one_body_merge_clean() {
    rt::testing::check(|| {
        let base: Str = Str::lit("fn f() {\n    let a = 1\n    let b = 2\n    let c = 3\n}\n");
        let ours: Str =
            Str::lit("fn f() -> u64 {\n    let a = 1\n    let b = 2\n    let c = 3\n}\n");
        let theirs: Str = Str::lit("fn f() {\n    let a = 1\n    let b = 2\n    let c = 4\n}\n");
        let want: Str =
            Str::lit("fn f() -> u64 {\n    let a = 1\n    let b = 2\n    let c = 4\n}\n");
        assert!(clean(&base, &ours, &theirs, &want));
        Ok(())
    });
}

#[test]
fn t_3_way_one_side_equal_to_base_takes_the_other_side_byte_for_byte() {
    rt::testing::check(|| {
        let base: Str = Str::lit("a\nb\nc\n");
        let theirs: Str = Str::lit("a\nB\nc\nd\n");
        assert!(clean(&base, &base, &theirs, &theirs));
        assert!(clean(&base, &theirs, &base, &theirs));
        Ok(())
    });
}

#[test]
fn t_3_way_merging_a_side_with_itself_is_that_side_byte_for_byte_crlf_and_no_final_newline_too() {
    rt::testing::check(|| {
        let crlf: Str = Str::lit("a\r\nb\r\nc\r\n");
        assert!(clean("x\n", &crlf, &crlf, &crlf));
        assert!(clean(&crlf, &crlf, &crlf, &crlf));
        let bare: Str = Str::lit("a\nb");
        assert!(clean("q\n", &bare, &bare, &bare));
        assert!(clean(&bare, &bare, &bare, &bare));
        Ok(())
    });
}

#[test]
fn t_3_way_a_convergent_edit_on_both_sides_is_one_copy_and_no_conflict() {
    rt::testing::check(|| {
        let base: Str = Str::lit("a\nb\nc\n");
        let both: Str = Str::lit("a\nB\nc\n");
        assert!(clean(&base, &both, &both, &both));
        Ok(())
    });
}

#[test]
fn t_3_way_a_real_conflict_writes_l_wide_merge_markers_and_counts_one_hunk() {
    rt::testing::check(|| {
        let out = merge_lines_3way(
            b"a\nb\n",
            b"a\nX\n",
            b"a\nY\n",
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
        assert_eq!(out.conflicts, 1);
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert!(text.contains("<<<<<<<\nX\n=======\nY\n>>>>>>>\n"));
        Ok(())
    });
}

#[test]
fn t_3_way_marker_width_follows_git_s_l_and_labels_ride_the_markers() {
    rt::testing::check(|| {
        let out = merge_lines_3way(
            b"a\n",
            b"b\n",
            b"c\n",
            &Merge3Options {
                marker_size: 12,
                style: ConflictStyle::Merge,
                base_label: Str::lit("base"),
                ours_label: Str::lit("ours"),
                theirs_label: Str::lit("theirs"),
                union_lists: false,
                eol: Str::new(),
            },
        );
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert!(text.contains("<<<<<<<<<<<< ours\n"));
        assert!(text.contains("============\n"));
        assert!(text.contains(">>>>>>>>>>>> theirs\n"));
        Ok(())
    });
}

#[test]
fn t_3_way_marker_width_0_falls_back_to_7_and_99_clamps_to_64() {
    rt::testing::check(|| {
        let zero = merge_lines_3way(
            b"a\n",
            b"b\n",
            b"c\n",
            &Merge3Options {
                marker_size: 0,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        let ztext: Str = bytes_to_str(&zero.bytes).unwrap_or_default();
        assert!(ztext.contains("<<<<<<<\n"));
        let wide = merge_lines_3way(
            b"a\n",
            b"b\n",
            b"c\n",
            &Merge3Options {
                marker_size: 99,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        let wtext: Str = bytes_to_str(&wide.bytes).unwrap_or_default();
        assert!(
            wtext.contains("================================================================\n")
        );
        Ok(())
    });
}

#[test]
fn t_3_way_diff3_carries_the_base_section() {
    rt::testing::check(|| {
        let out = merge_lines_3way(
            b"base\n",
            b"ours\n",
            b"theirs\n",
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Diff3,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert!(text.contains("|||||||\nbase\n=======\n"));
        Ok(())
    });
}

#[test]
fn t_3_way_zdiff3_peels_the_lines_both_sides_agree_on_out_of_the_markers() {
    rt::testing::check(|| {
        let base: Str = Str::lit("same\nold-a\nold-b\nsame2\n");
        let ours: Str = Str::lit("same\nA\nold-b\nsame2\n");
        let theirs: Str = Str::lit("same\nB\nold-b\nsame2\n");
        let out = merge_lines_3way(
            base.as_bytes(),
            ours.as_bytes(),
            theirs.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Zdiff3,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert!(text.starts_with("same\n<<<<<<<\nA\n"));
        assert!(text.ends_with(">>>>>>>\nold-b\nsame2\n"));
        Ok(())
    });
}

#[test]
fn t_3_way_crlf_files_keep_crlf_markers_and_crlf_body() {
    rt::testing::check(|| {
        let base: Str = Str::lit("a\r\nb\r\n");
        let ours: Str = Str::lit("a\r\nX\r\n");
        let theirs: Str = Str::lit("a\r\nY\r\n");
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
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert!(text.contains("<<<<<<<\r\nX\r\n=======\r\nY\r\n>>>>>>>\r\n"));
        Ok(())
    });
}

#[test]
fn t_3_way_a_file_with_no_final_newline_keeps_its_conflict_markers_on_their_own_lines() {
    rt::testing::check(|| {
        let out = merge_lines_3way(
            b"a",
            b"x",
            b"y",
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
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert!(text.contains("<<<<<<<\nx\n=======\ny\n>>>>>>>\n"));
        Ok(())
    });
}

#[test]
fn t_3_way_a_one_line_list_conflict_resolves_by_order_preserving_set_union() {
    rt::testing::check(|| {
        let base: Str = Str::lit("    @derive(Eq, Show)\n");
        let ours: Str = Str::lit("    @derive(Eq, Show, Hash)\n");
        let theirs: Str = Str::lit("    @derive(Eq, Ord, Show)\n");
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
                union_lists: true,
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 0);
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        // Ours wrote Eq, Show, Hash (not sorted), so the union keeps ours' order and appends theirs.
        assert_eq!(&*text, "    @derive(Eq, Show, Hash, Ord)\n");
        Ok(())
    });
}

#[test]
fn t_3_way_two_sorted_list_sides_union_into_one_sorted_list() {
    rt::testing::check(|| {
        let base: Str = Str::lit("    fails { NotFound, Malformed }\n");
        let ours: Str = Str::lit("    fails { IoFailed, Malformed, NotFound }\n");
        let theirs: Str = Str::lit("    fails { NotFound, Malformed, Overflow }\n");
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
                union_lists: true,
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 0);
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert_eq!(
            &*text,
            "    fails { IoFailed, Malformed, NotFound, Overflow }\n"
        );
        Ok(())
    });
}

#[test]
fn t_3_way_set_union_also_drops_a_member_the_other_side_deleted() {
    rt::testing::check(|| {
        let base: Str = Str::lit("    needs { std.sys.Fs, std.sys.Env }\n");
        let ours: Str = Str::lit("    needs { std.sys.Fs, std.sys.Env, std.sys.Stdio }\n");
        let theirs: Str = Str::lit("    needs { std.sys.Fs }\n");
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
                union_lists: true,
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 0);
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert_eq!(&*text, "    needs { std.sys.Fs, std.sys.Stdio }\n");
        Ok(())
    });
}

#[test]
fn t_3_way_a_numeric_list_conflict_is_never_unioned() {
    rt::testing::check(|| {
        let base: Str = Str::lit("let xs = [1, 2]\n");
        let ours: Str = Str::lit("let xs = [1, 2, 3]\n");
        let theirs: Str = Str::lit("let xs = [1, 9]\n");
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
                union_lists: true,
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 1);
        Ok(())
    });
}

#[test]
fn t_3_way_delete_against_modify_is_one_conflict_and_keeps_both_sides() {
    rt::testing::check(|| {
        let base: Str = Str::lit("a\nb\nc\n");
        let ours: Str = Str::lit("a\nc\n");
        let theirs: Str = Str::lit("a\nB\nc\n");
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
        assert_eq!(out.conflicts, 1);
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert!(text.starts_with("a\n<<<<<<<\n"));
        assert!(text.ends_with(">>>>>>>\nc\n"));
        Ok(())
    });
}

#[test]
fn t_3_way_appends_separated_by_one_unchanged_line_both_land_in_place() {
    rt::testing::check(|| {
        let base: Str = Str::lit("a\nb\n");
        let ours: Str = Str::lit("a\nours-1\nb\n");
        let theirs: Str = Str::lit("a\nb\ntheirs-1\n");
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
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert_eq!(&*text, "a\nours-1\nb\ntheirs-1\n");
        Ok(())
    });
}

#[test]
fn t_3_way_two_different_insertions_at_one_point_conflict_as_plain_text_diff3_must() {
    rt::testing::check(|| {
        let base: Str = Str::lit("a\n");
        let ours: Str = Str::lit("a\nours-1\n");
        let theirs: Str = Str::lit("a\ntheirs-1\n");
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
        assert_eq!(out.conflicts, 1);
        Ok(())
    });
}

#[test]
fn t_3_way_a_sorted_list_side_meeting_a_base_longer_than_theirs_unions_without_reading_past_theirs()
{
    rt::testing::check(|| {
        // `atoms_sorted` once read base's atoms through theirs' bytes: a base line longer than theirs
        // indexed past theirs' end.
        let base: Str = Str::lit("@derive(Debug, Eq, Hash, Show)\n");
        let ours: Str = Str::lit("@derive(Debug, Eq, Hash, Ord, Show)\n");
        let theirs: Str = Str::lit("@derive(Eq)\n");
        let out = merge_lines_3way(
            base.as_bytes(),
            ours.as_bytes(),
            theirs.as_bytes(),
            &Merge3Options {
                union_lists: true,
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 0);
        assert!(&out.bytes == b"@derive(Eq, Ord)\n");
        Ok(())
    });
}

#[test]
fn t_3_way_a_one_side_deletion_before_a_later_conflict_keeps_the_other_side_s_lines_aligned() {
    rt::testing::check(|| {
        // Ours deletes `b` and rewrites `d e`; theirs rewrites `e`. Theirs' conflict section must
        // read its own `d`, not the `c` a stale offset would land on.
        let base: Str = Str::lit("a\nb\nc\nd\ne\nf\n");
        let ours: Str = Str::lit("a\nc\nD\nE\nf\n");
        let theirs: Str = Str::lit("a\nb\nc\nd\nT\nf\n");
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
        assert_eq!(out.conflicts, 1);
        assert!(&out.bytes == b"a\nc\n<<<<<<<\nD\nE\n=======\nd\nT\n>>>>>>>\nf\n");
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
        assert_eq!(mirror.conflicts, 1);
        assert!(&mirror.bytes == b"a\nc\n<<<<<<<\nd\nT\n=======\nD\nE\n>>>>>>>\nf\n");
        Ok(())
    });
}

#[test]
fn t_3_way_a_one_side_deletion_between_two_conflicts_keeps_every_later_cluster_exact() {
    rt::testing::check(|| {
        let base: Str = Str::lit("a\nb\nc\nd\ne\nf\ng\nh\n");
        let ours: Str = Str::lit("a\nB\nc\ne\nF\nG\nh\n");
        let theirs: Str = Str::lit("a\nX\nc\nd\ne\nf\nT\nh\n");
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
        assert_eq!(out.conflicts, 2);
        assert!(&out.bytes == b"a\n<<<<<<<\nB\n=======\nX\n>>>>>>>\nc\ne\n<<<<<<<\nF\nG\n=======\nf\nT\n>>>>>>>\nh\n");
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
        assert_eq!(mirror.conflicts, 2);
        assert!(&mirror.bytes == b"a\n<<<<<<<\nX\n=======\nB\n>>>>>>>\nc\ne\n<<<<<<<\nf\nT\n=======\nF\nG\n>>>>>>>\nh\n");
        Ok(())
    });
}

#[test]
fn t_3_way_a_replaced_line_next_to_the_other_side_s_insertion_conflicts_symmetrically_matching_git_merge_file()
 {
    rt::testing::check(|| {
        let out = merge_lines_3way(
            b"a\nb\n",
            b"A\nb\n",
            b"a\nmid\nb\n",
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
        assert_eq!(out.conflicts, 1);
        assert!(&out.bytes == b"<<<<<<<\nA\n=======\na\nmid\n>>>>>>>\nb\n");
        let mirror = merge_lines_3way(
            b"a\nb\n",
            b"a\nmid\nb\n",
            b"A\nb\n",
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
        assert_eq!(mirror.conflicts, 1);
        assert!(&mirror.bytes == b"<<<<<<<\na\nmid\n=======\nA\n>>>>>>>\nb\n");
        let d3 = merge_lines_3way(
            b"a\nb\n",
            b"A\nb\n",
            b"a\nmid\nb\n",
            &Merge3Options {
                style: ConflictStyle::Diff3,
                marker_size: 7,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(d3.conflicts, 1);
        assert!(&d3.bytes == b"<<<<<<<\nA\n|||||||\na\n=======\na\nmid\n>>>>>>>\nb\n");
        Ok(())
    });
}

#[test]
fn t_3_way_adjacent_line_edits_and_delete_next_to_insert_conflict_symmetrically_matching_git_merge_file()
 {
    rt::testing::check(|| {
        // Adjacent replacements conflict.
        let adj = merge_lines_3way(
            b"a\nb\n",
            b"A\nb\n",
            b"a\nB\n",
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
        assert_eq!(adj.conflicts, 1);
        assert!(&adj.bytes == b"<<<<<<<\nA\nb\n=======\na\nB\n>>>>>>>\n");
        let adj_m = merge_lines_3way(
            b"a\nb\n",
            b"a\nB\n",
            b"A\nb\n",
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
        assert_eq!(adj_m.conflicts, 1);
        assert!(&adj_m.bytes == b"<<<<<<<\na\nB\n=======\nA\nb\n>>>>>>>\n");
        // Delete next to insert conflicts.
        let di = merge_lines_3way(
            b"a\nb\n",
            b"b\n",
            b"a\nmid\nb\n",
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
        assert_eq!(di.conflicts, 1);
        assert!(&di.bytes == b"<<<<<<<\n=======\na\nmid\n>>>>>>>\nb\n");
        let di_m = merge_lines_3way(
            b"a\nb\n",
            b"a\nmid\nb\n",
            b"b\n",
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
        assert_eq!(di_m.conflicts, 1);
        assert!(&di_m.bytes == b"<<<<<<<\na\nmid\n=======\n>>>>>>>\nb\n");
        // Insert right before a replacement conflicts.
        let ir = merge_lines_3way(
            b"a\nb\n",
            b"mid\na\nb\n",
            b"A\nb\n",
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
        assert_eq!(ir.conflicts, 1);
        assert!(&ir.bytes == b"<<<<<<<\nmid\na\n=======\nA\n>>>>>>>\nb\n");
        let ir_m = merge_lines_3way(
            b"a\nb\n",
            b"A\nb\n",
            b"mid\na\nb\n",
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
        assert_eq!(ir_m.conflicts, 1);
        assert!(&ir_m.bytes == b"<<<<<<<\nA\n=======\nmid\na\n>>>>>>>\nb\n");
        // Delete next to replacement conflicts.
        let dr = merge_lines_3way(
            b"a\nb\nc\n",
            b"b\nc\n",
            b"a\nB\nc\n",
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
        assert_eq!(dr.conflicts, 1);
        assert!(&dr.bytes == b"<<<<<<<\nb\n=======\na\nB\n>>>>>>>\nc\n");
        let dr_m = merge_lines_3way(
            b"a\nb\nc\n",
            b"a\nB\nc\n",
            b"b\nc\n",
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
        assert_eq!(dr_m.conflicts, 1);
        assert!(&dr_m.bytes == b"<<<<<<<\na\nB\n=======\nb\n>>>>>>>\nc\n");
        // Empty base with distinct insertions conflicts; identical insertions still merge clean.
        let emp = merge_lines_3way(
            b"",
            b"a\n",
            b"b\n",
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
        assert_eq!(emp.conflicts, 1);
        assert!(&emp.bytes == b"<<<<<<<\na\n=======\nb\n>>>>>>>\n");
        let emp_m = merge_lines_3way(
            b"",
            b"b\n",
            b"a\n",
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
        assert_eq!(emp_m.conflicts, 1);
        assert!(&emp_m.bytes == b"<<<<<<<\nb\n=======\na\n>>>>>>>\n");
        assert!(clean("a\n", "a\n1\n", "a\n1\n", "a\n1\n"));
        // One unchanged separating line keeps both edits clean.
        assert!(clean("a\nb\nc\n", "A\nb\nc\n", "a\nb\nC\n", "A\nb\nC\n"));
        assert!(clean("a\nb\nc\n", "a\nb\nC\n", "A\nb\nc\n", "A\nb\nC\n"));
        assert!(clean("a\n", "0\na\n", "a\n1\n", "0\na\n1\n"));
        assert!(clean("a\n", "a\n1\n", "0\na\n", "0\na\n1\n"));
        Ok(())
    });
}

#[test]
fn t_3_way_ordinary_one_line_expressions_never_union_even_with_union_lists_on() {
    rt::testing::check(|| {
        let arr = merge_lines_3way(
            b"    let hosts = [\"prod\"]\n",
            b"    let hosts = [\"stage\"]\n",
            b"    let hosts = [\"local\"]\n",
            &Merge3Options {
                union_lists: true,
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                eol: Str::new(),
            },
        );
        assert_eq!(arr.conflicts, 1);
        let arr_text: Str = bytes_to_str(&arr.bytes).unwrap_or_default();
        assert!(!arr_text.contains("[\"local\", \"stage\"]"));
        let call = merge_lines_3way(
            b"    helper(a)\n",
            b"    helper(b)\n",
            b"    helper(c)\n",
            &Merge3Options {
                union_lists: true,
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                eol: Str::new(),
            },
        );
        assert_eq!(call.conflicts, 1);
        assert!(
            !bytes_to_str(&call.bytes)
                .unwrap_or_default()
                .contains("helper(b, c)")
        );
        let quoted = merge_lines_3way(
            b"    log(\"a,z\")\n",
            b"    log(\"a,m\")\n",
            b"    log(\"c,z\")\n",
            &Merge3Options {
                union_lists: true,
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                eol: Str::new(),
            },
        );
        assert_eq!(quoted.conflicts, 1);
        assert!(
            !bytes_to_str(&quoted.bytes)
                .unwrap_or_default()
                .contains("log(\"c, m\")")
        );
        Ok(())
    });
}

#[test]
fn t_3_way_a_derive_attribute_line_still_unions_while_a_prefixed_call_line_conflicts() {
    rt::testing::check(|| {
        let ok = merge_lines_3way(
            b"    @derive(Eq)\n",
            b"    @derive(Eq, Show)\n",
            b"    @derive(Eq, Hash)\n",
            &Merge3Options {
                union_lists: true,
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                eol: Str::new(),
            },
        );
        assert_eq!(ok.conflicts, 0);
        assert_eq!(
            &*bytes_to_str(&ok.bytes).unwrap_or_default(),
            "    @derive(Eq, Hash, Show)\n"
        );
        // The same delimiters with a call in front are positional arguments, not set members.
        let call = merge_lines_3way(
            b"    wrap(a)\n",
            b"    wrap(a, b)\n",
            b"    wrap(a, c)\n",
            &Merge3Options {
                union_lists: true,
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                eol: Str::new(),
            },
        );
        assert_eq!(call.conflicts, 1);
        Ok(())
    });
}

#[test]
fn t_3_way_detect_eol_returns_crlf_lf_or_none_for_bare_cr_and_empty_input() {
    rt::testing::check(|| {
        assert!(matches!(detect_eol(b""), None));
        assert!(matches!(detect_eol(b"a\nb\n"), Some(Ending::Lf)));
        assert!(matches!(detect_eol(b"a\rb\rc"), None));
        assert!(matches!(detect_eol(b"a\r"), None));
        assert!(matches!(detect_eol(b"a\r\nb\n"), Some(Ending::Crlf)));
        assert!(matches!(detect_eol(b"a\r\rb\r\nc"), Some(Ending::Crlf)));
        assert!(matches!(detect_eol(b"a\nb\r\n"), Some(Ending::Crlf)));
        Ok(())
    });
}

#[test]
fn t_3_way_merge_diff3_and_zdiff3_conflict_blocks_format_exactly_at_every_boundary() {
    rt::testing::check(|| {
        let merge = conflict_block(
            b"b\n",
            b"X\n",
            b"Y\n",
            &Merge3Options {
                style: ConflictStyle::Merge,
                marker_size: 7,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(merge.conflicts, 1);
        assert!(&merge.bytes == b"<<<<<<<\nX\n=======\nY\n>>>>>>>\n");
        let diff3 = conflict_block(
            b"b\n",
            b"X\n",
            b"Y\n",
            &Merge3Options {
                style: ConflictStyle::Diff3,
                marker_size: 7,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(diff3.conflicts, 1);
        assert!(&diff3.bytes == b"<<<<<<<\nX\n|||||||\nb\n=======\nY\n>>>>>>>\n");
        let zdiff3 = conflict_block(
            b"same\nold\nend\n",
            b"same\nA\nend\n",
            b"same\nB\nend\n",
            &Merge3Options {
                style: ConflictStyle::Zdiff3,
                marker_size: 7,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(zdiff3.conflicts, 1);
        assert!(&zdiff3.bytes == b"same\n<<<<<<<\nA\n|||||||\nold\n=======\nB\n>>>>>>>\nend\n");
        let bare = conflict_block(
            b"b",
            b"X",
            b"Y",
            &Merge3Options {
                style: ConflictStyle::Merge,
                marker_size: 7,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(bare.conflicts, 1);
        assert!(&bare.bytes == b"<<<<<<<\nX\n=======\nY\n>>>>>>>\n");
        let crlf = conflict_block(
            b"b\r\n",
            b"X\r\n",
            b"Y\r\n",
            &Merge3Options {
                style: ConflictStyle::Diff3,
                marker_size: 7,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(crlf.conflicts, 1);
        assert!(&crlf.bytes == b"<<<<<<<\r\nX\r\n|||||||\r\nb\r\n=======\r\nY\r\n>>>>>>>\r\n");
        Ok(())
    });
}

#[test]
fn t_3_way_zdiff3_peels_the_base_section_s_shared_prefix_and_suffix_too() {
    rt::testing::check(|| {
        let base: Str = Str::lit("fn f() {\n    a\n    X\n    z\n}\n");
        let ours: Str = Str::lit("fn f() {\n    a\n    A\n    z\n}\n");
        let theirs: Str = Str::lit("fn f() {\n    a\n    B\n    z\n}\n");
        let out = conflict_block(
            base.as_bytes(),
            ours.as_bytes(),
            theirs.as_bytes(),
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Zdiff3,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(out.conflicts, 1);
        let text: Str = bytes_to_str(&out.bytes).unwrap_or_default();
        assert_eq!(
            &*text,
            "fn f() {\n    a\n<<<<<<<\n    A\n|||||||\n    X\n=======\n    B\n>>>>>>>\n    z\n}\n"
        );
        assert!(!text.contains("|    a\n") && !text.contains("z\n}\n    z"));
        Ok(())
    });
}

#[test]
fn t_3_way_set_union_drops_duplicate_elements_in_ours_on_both_small_and_large_lists() {
    rt::testing::check(|| {
        let options = Merge3Options {
            union_lists: true,
            marker_size: 7,
            style: ConflictStyle::Merge,
            base_label: Str::new(),
            ours_label: Str::new(),
            theirs_label: Str::new(),
            eol: Str::new(),
        };
        let small = merge_lines_3way(
            b"@derive(A)\n",
            b"@derive(A, B, B)\n",
            b"@derive(A, C, C)\n",
            &options,
        );
        assert!(
            small.conflicts == 0
                && bytes_to_str(&small.bytes).unwrap_or_default() == "@derive(A, B, C)\n"
        );
        let unsorted = merge_lines_3way(
            b"@derive(A)\n",
            b"@derive(Z, A, B, Z)\n",
            b"@derive(A, M)\n",
            &options,
        );
        assert!(
            unsorted.conflicts == 0
                && bytes_to_str(&unsorted.bytes).unwrap_or_default() == "@derive(Z, A, B, M)\n"
        );
        let dropped = merge_lines_3way(
            b"@derive(A, B)\n",
            b"@derive(A, B, B, C)\n",
            b"@derive(A, D)\n",
            &options,
        );
        assert!(
            dropped.conflicts == 0
                && bytes_to_str(&dropped.bytes).unwrap_or_default() == "@derive(A, C, D)\n"
        );
        let base_big = "@derive(A1, A2, A3, A4, A5, A6)\n";
        let ours_big = "@derive(A1, A2, A3, A4, A5, A6, B1, B1)\n";
        let theirs_big = "@derive(A1, A2, A3, A4, A5, A6, C1)\n";
        let large = merge_lines_3way(
            base_big.as_bytes(),
            ours_big.as_bytes(),
            theirs_big.as_bytes(),
            &options,
        );
        assert!(
            large.conflicts == 0
                && bytes_to_str(&large.bytes).unwrap_or_default()
                    == "@derive(A1, A2, A3, A4, A5, A6, B1, C1)\n"
        );
        let ours_big_unsorted = "@derive(Z1, A1, A2, A3, A4, A5, A6, Z1)\n";
        let large_unsorted = merge_lines_3way(
            base_big.as_bytes(),
            ours_big_unsorted.as_bytes(),
            theirs_big.as_bytes(),
            &options,
        );
        assert!(
            large_unsorted.conflicts == 0
                && bytes_to_str(&large_unsorted.bytes).unwrap_or_default()
                    == "@derive(Z1, A1, A2, A3, A4, A5, A6, C1)\n"
        );
        Ok(())
    });
}

#[test]
fn t_3_way_identical_side_shortcuts_and_lazy_eol_preserve_crlf_from_stripped_prefix() {
    rt::testing::check(|| {
        let id1 = merge_lines_3way(
            b"a\nb",
            b"a\nb",
            b"x\ny",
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
        assert!(id1.conflicts == 0 && &id1.bytes == b"x\ny");
        let id2 = merge_lines_3way(
            b"a\nb",
            b"x\ny",
            b"a\nb",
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
        assert!(id2.conflicts == 0 && &id2.bytes == b"x\ny");
        let id3 = merge_lines_3way(
            b"a\nb",
            b"same",
            b"same",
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
        assert!(id3.conflicts == 0 && &id3.bytes == b"same");
        let base = "hdr\r\nmid\nsuf\n";
        let ours = "hdr\r\nours\nsuf\n";
        let theirs = "hdr\r\ntheirs\nsuf\n";
        let m = merge_lines_3way(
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
        assert!(
            m.conflicts == 1
                && &m.bytes == b"hdr\r\n<<<<<<<\r\nours\n=======\r\ntheirs\n>>>>>>>\r\nsuf\n"
        );
        Ok(())
    });
}

#[test]
fn t_3_way_shared_suffix_does_not_overlap_a_pair_s_longer_common_prefix() {
    rt::testing::check(|| {
        let opts = Merge3Options {
            marker_size: 7,
            style: ConflictStyle::Merge,
            base_label: Str::new(),
            ours_label: Str::new(),
            theirs_label: Str::new(),
            union_lists: false,
            eol: Str::new(),
        };
        let ins = merge_lines_3way(b"x\n", b"x\nx\n", b"z\nx\n", &opts);
        assert!(ins.conflicts == 0 && &ins.bytes == b"z\nx\nx\n");
        let del = merge_lines_3way(b"x\nx\n", b"x\n", b"z\nx\nx\n", &opts);
        assert!(del.conflicts == 0 && &del.bytes == b"z\nx\n");
        let mid = merge_lines_3way(b"a\nx\n", b"a\nx\nx\n", b"b\nx\n", &opts);
        assert!(mid.conflicts == 0 && &mid.bytes == b"b\nx\nx\n");
        let dup = merge_lines_3way(b"a\na\na\n", b"a\na\n", b"b\na\na\n", &opts);
        assert!(dup.conflicts == 0 && &dup.bytes == b"b\na\n");
        let dup_swap = merge_lines_3way(b"a\na\na\n", b"b\na\na\n", b"a\na\n", &opts);
        assert!(dup_swap.conflicts == 0 && &dup_swap.bytes == b"b\na\n");
        Ok(())
    });
}

#[test]
fn t_3_way_union_lists_falls_back_to_conflict_when_disjoint_deletions_empty_the_list() {
    rt::testing::check(|| {
        let opts = Merge3Options {
            union_lists: true,
            marker_size: 7,
            style: ConflictStyle::Merge,
            base_label: Str::new(),
            ours_label: Str::new(),
            theirs_label: Str::new(),
            eol: Str::new(),
        };
        let d = merge_lines_3way(
            b"@derive(Eq, Show)\n",
            b"@derive(Eq)\n",
            b"@derive(Show)\n",
            &opts,
        );
        assert_eq!(d.conflicts, 1);
        let n = merge_lines_3way(
            b"needs { a, b }\n",
            b"needs { a }\n",
            b"needs { b }\n",
            &opts,
        );
        assert_eq!(n.conflicts, 1);
        // Non-empty disjoint deletion still merges cleanly.
        let ok = merge_lines_3way(
            b"@derive(Copy, Eq, Show)\n",
            b"@derive(Copy, Eq)\n",
            b"@derive(Copy, Show)\n",
            &opts,
        );
        assert!(ok.conflicts == 0 && &ok.bytes == b"@derive(Copy)\n");
        Ok(())
    });
}

#[test]
fn t_3_way_eol_auto_detection_falls_through_inputs_that_contain_no_line_break() {
    rt::testing::check(|| {
        let labels = Merge3Options {
            ours_label: Str::lit("ours"),
            theirs_label: Str::lit("theirs"),
            marker_size: 7,
            style: ConflictStyle::Merge,
            base_label: Str::new(),
            union_lists: false,
            eol: Str::new(),
        };
        let want_crlf = "<<<<<<< ours\r\n2.0\r\n=======\r\n3.0\r\n>>>>>>> theirs\r\n";
        let want_empty = "<<<<<<< ours\r\n=======\r\n3.0\r\n>>>>>>> theirs\r\n";
        let want_bare_cr = "<<<<<<< ours\r\n2.0\r\r\n=======\r\n3.0\r\n>>>>>>> theirs\r\n";
        let want_lf = "<<<<<<< ours\n2.0\n=======\n3.0\r\n>>>>>>> theirs\n";
        let want_base_crlf = "<<<<<<< ours\r\n2.0\r\n=======\r\n3.0\n>>>>>>> theirs\r\n";
        assert!(marked("1.0\r\n", "2.0", "3.0\r\n", &labels, want_crlf));
        assert!(marked("1.0", "2.0", "3.0\r\n", &labels, want_crlf));
        assert!(marked("1.0", "", "3.0\r\n", &labels, want_empty));
        assert!(marked("1.0\r\n", "2.0\r", "3.0\r\n", &labels, want_bare_cr));
        assert!(marked("1.0\r\n", "2.0\n", "3.0\r\n", &labels, want_lf));
        assert!(marked("1.0\r\n", "2.0", "3.0\n", &labels, want_base_crlf));
        let forced_lf = Merge3Options {
            ours_label: Str::lit("ours"),
            theirs_label: Str::lit("theirs"),
            eol: Str::lit("\n"),
            marker_size: 7,
            style: ConflictStyle::Merge,
            base_label: Str::new(),
            union_lists: false,
        };
        assert!(marked("1.0\r\n", "2.0", "3.0\r\n", &forced_lf, want_lf));
        let block_base = conflict_block(b"1.0\r\n", b"2.0", b"3.0\r\n", &labels);
        assert_eq!(block_base.conflicts, 1);
        assert!(&block_base.bytes == want_crlf.as_bytes());
        Ok(())
    });
}
