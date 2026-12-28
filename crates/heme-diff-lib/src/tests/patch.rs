//! `pkg/diff/patch_tests.blood`.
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
use crate::tests_merge3_slide::*;
use crate::*;

/// Collects every row from `patch_rows(patch)` and verifies the lossless partition invariant:
/// `raw` spans cover `0..patch.len()` contiguously and trailing `next()` calls stay `.None`.
pub(crate) fn collect_rows(patch: &[u8]) -> Vec<PatchRow> {
    let mut it = patch_rows(patch);
    let mut out: Vec<PatchRow> = Vec::new();
    let mut cursor: u64 = 0;
    while let Some(row) = it.next() {
        let raw = row.raw();
        assert_eq!(raw.start, cursor);
        assert!(raw.end > raw.start);
        assert!(raw.end <= patch.len() as u64);
        cursor = raw.end;
        out.push(row);
    }
    assert_eq!(cursor, patch.len() as u64);
    assert!(matches!(it.next(), None));
    assert!(matches!(it.next(), None));
    out
}

pub(crate) fn span_eq(patch: &[u8], span: Span, want: &str) -> bool {
    span.slice(patch) == want.as_bytes()
}

pub(crate) fn count_rows_zero_alloc(patch: &[u8]) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut it = patch_rows(patch);
    let mut n: u64 = 0;
    while matches!(it.next(), Some(_)) {
        n += 1;
    }
    if matches!(it.next(), Some(_)) {
        n += 1;
    }
    n
}

#[test]
fn patch_rows_single_file_and_multi_file_git_diffs_track_lines_and_spans() {
    rt::testing::check(|| {
        let patch = "diff --git a/one.txt b/one.txt\nindex 111..222 100644\n--- a/one.txt\n+++ b/one.txt\n@@ -10,3 +10,3 @@ fn demo()\n keep\n-old\n+new\n end\ndiff --git a/two.txt b/two.txt\n--- a/two.txt\n+++ b/two.txt\n@@ -1,1 +1,1 @@\n-x\n+y\n";
        let rows = collect_rows(patch.as_bytes());
        assert_eq!(rows.len() as u64, 15);
        assert!(
            (match rows[0] {
                PatchRow::Meta { text, raw } =>
                    span_eq(patch.as_bytes(), text, "diff --git a/one.txt b/one.txt")
                        && span_eq(patch.as_bytes(), raw, "diff --git a/one.txt b/one.txt\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[1] {
                PatchRow::Meta { text, .. } =>
                    span_eq(patch.as_bytes(), text, "index 111..222 100644"),
                _ => false,
            })
        );
        assert!(
            (match rows[2] {
                PatchRow::OldFile { label, raw } =>
                    span_eq(patch.as_bytes(), label, "a/one.txt")
                        && span_eq(patch.as_bytes(), raw, "--- a/one.txt\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[3] {
                PatchRow::NewFile { label, raw } =>
                    span_eq(patch.as_bytes(), label, "b/one.txt")
                        && span_eq(patch.as_bytes(), raw, "+++ b/one.txt\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[4] {
                PatchRow::HunkHeader {
                    header,
                    section,
                    raw,
                } => {
                    header
                        == (HunkHeader {
                            a_start: 10,
                            a_count: 3,
                            b_start: 10,
                            b_count: 3,
                        })
                        && span_eq(patch.as_bytes(), section, "fn demo()")
                        && span_eq(patch.as_bytes(), raw, "@@ -10,3 +10,3 @@ fn demo()\n")
                }
                _ => false,
            })
        );
        assert!(
            (match rows[5] {
                PatchRow::Context {
                    old_line,
                    new_line,
                    text,
                    raw,
                } => {
                    old_line == 10
                        && new_line == 10
                        && span_eq(patch.as_bytes(), text, "keep")
                        && span_eq(patch.as_bytes(), raw, " keep\n")
                }
                _ => false,
            })
        );
        assert!(
            (match rows[6] {
                PatchRow::Delete {
                    old_line,
                    text,
                    raw,
                } =>
                    old_line == 11
                        && span_eq(patch.as_bytes(), text, "old")
                        && span_eq(patch.as_bytes(), raw, "-old\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[7] {
                PatchRow::Add {
                    new_line,
                    text,
                    raw,
                } =>
                    new_line == 11
                        && span_eq(patch.as_bytes(), text, "new")
                        && span_eq(patch.as_bytes(), raw, "+new\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[8] {
                PatchRow::Context {
                    old_line,
                    new_line,
                    text,
                    ..
                } => old_line == 12 && new_line == 12 && span_eq(patch.as_bytes(), text, "end"),
                _ => false,
            })
        );
        assert!(
            (match rows[9] {
                PatchRow::Meta { text, .. } =>
                    span_eq(patch.as_bytes(), text, "diff --git a/two.txt b/two.txt"),
                _ => false,
            })
        );
        assert!(
            (match rows[10] {
                PatchRow::OldFile { label, .. } => span_eq(patch.as_bytes(), label, "a/two.txt"),
                _ => false,
            })
        );
        assert!(
            (match rows[11] {
                PatchRow::NewFile { label, .. } => span_eq(patch.as_bytes(), label, "b/two.txt"),
                _ => false,
            })
        );
        assert!(
            (match rows[12] {
                PatchRow::HunkHeader {
                    header, section, ..
                } => {
                    header
                        == (HunkHeader {
                            a_start: 1,
                            a_count: 1,
                            b_start: 1,
                            b_count: 1,
                        })
                        && section.is_empty()
                }
                _ => false,
            })
        );
        assert!(
            (match rows[13] {
                PatchRow::Delete { old_line, text, .. } =>
                    old_line == 1 && span_eq(patch.as_bytes(), text, "x"),
                _ => false,
            })
        );
        assert!(
            (match rows[14] {
                PatchRow::Add { new_line, text, .. } =>
                    new_line == 1 && span_eq(patch.as_bytes(), text, "y"),
                _ => false,
            })
        );
        Ok(())
    });
}

#[test]
fn patch_rows_triple_dash_and_triple_plus_stay_body_lines_inside_an_active_hunk() {
    rt::testing::check(|| {
        let patch = "--- a/first\n+++ b/first\n@@ -1,2 +1,2 @@\n--- foo\n keep\n+++ bar\n--- a/other\n+++ b/other\n---\n---\ta/tab\t2026\n+++\tb/tab\t2026\n";
        let rows = collect_rows(patch.as_bytes());
        assert_eq!(rows.len() as u64, 11);
        assert!(
            (match rows[3] {
                PatchRow::Delete { old_line, text, .. } =>
                    old_line == 1 && span_eq(patch.as_bytes(), text, "-- foo"),
                _ => false,
            })
        );
        assert!(
            (match rows[4] {
                PatchRow::Context {
                    old_line,
                    new_line,
                    text,
                    ..
                } => old_line == 2 && new_line == 1 && span_eq(patch.as_bytes(), text, "keep"),
                _ => false,
            })
        );
        assert!(
            (match rows[5] {
                PatchRow::Add { new_line, text, .. } =>
                    new_line == 2 && span_eq(patch.as_bytes(), text, "++ bar"),
                _ => false,
            })
        );
        // Hunk is now exhausted (a_rem == 0 && b_rem == 0), so the next file header starts a new file.
        assert!(
            (match rows[6] {
                PatchRow::OldFile { label, .. } => span_eq(patch.as_bytes(), label, "a/other"),
                _ => false,
            })
        );
        assert!(
            (match rows[7] {
                PatchRow::NewFile { label, .. } => span_eq(patch.as_bytes(), label, "b/other"),
                _ => false,
            })
        );
        // Bare "---" (without space/tab) is metadata, not a file header.
        assert!(
            (match rows[8] {
                PatchRow::Meta { text, .. } => span_eq(patch.as_bytes(), text, "---"),
                _ => false,
            })
        );
        // Tab-separated headers match is_file_header / is_plus_header.
        assert!(
            (match rows[9] {
                PatchRow::OldFile { label, .. } => span_eq(patch.as_bytes(), label, "a/tab\t2026"),
                _ => false,
            })
        );
        assert!(
            (match rows[10] {
                PatchRow::NewFile { label, .. } => span_eq(patch.as_bytes(), label, "b/tab\t2026"),
                _ => false,
            })
        );
        Ok(())
    });
}

#[test]
fn patch_rows_no_newline_markers_preserve_counts_and_target_context_add_delete_and_unknown() {
    rt::testing::check(|| {
        let patch = "\\ preamble\n@@ -1,1 +1,1 @@\n-a\n\\ No newline at end of file\n+b\n\\ No newline at end of file\n\\ trailing meta\n@@ -1,2 +1,2 @@\n-x\n+y\n z\n\\ No newline at end of file\n@@ -1,1 +1,1 @@\n\\ stray inside hunk\n-m\n+n\n";
        let rows = collect_rows(patch.as_bytes());
        assert_eq!(rows.len() as u64, 16);
        assert!(matches!(rows[0], PatchRow::Meta { .. }));
        assert!(matches!(rows[2], PatchRow::Delete { old_line: 1, .. }));
        assert!(
            (match rows[3] {
                PatchRow::NoNewline { target, raw } =>
                    target == NoNewlineTarget::Delete
                        && span_eq(patch.as_bytes(), raw, "\\ No newline at end of file\n"),
                _ => false,
            })
        );
        assert!(matches!(rows[4], PatchRow::Add { new_line: 1, .. }));
        assert!(
            (match rows[5] {
                PatchRow::NoNewline { target, .. } => target == NoNewlineTarget::Add,
                _ => false,
            })
        );
        // A second marker after the completed hunk already consumed its target is Meta.
        assert!(matches!(rows[6], PatchRow::Meta { .. }));
        assert!(
            (match rows[11] {
                PatchRow::NoNewline { target, .. } => target == NoNewlineTarget::Context,
                _ => false,
            })
        );
        // A marker inside a hunk with no preceding body row has target Unknown and does not consume counts.
        assert!(
            (match rows[13] {
                PatchRow::NoNewline { target, .. } => target == NoNewlineTarget::Unknown,
                _ => false,
            })
        );
        assert!(matches!(rows[14], PatchRow::Delete { old_line: 1, .. }));
        assert!(matches!(rows[15], PatchRow::Add { new_line: 1, .. }));
        Ok(())
    });
}

#[test]
fn patch_rows_shorthand_creation_deletion_and_section_heading_whitespace() {
    rt::testing::check(|| {
        let patch = "@@ -1 +1 @@\n-a\n+b\n@@ -0,0 +1,2 @@\n+one\n+two\n@@ -1,2 +0,0 @@\n-old1\n-old2\n@@ -5 +6 @@\tfn tab()\n-p\n+q\n@@ -5 +6 @@   indented\n-p\n+q\n";
        let rows = collect_rows(patch.as_bytes());
        assert_eq!(rows.len() as u64, 15);
        assert!(
            (match rows[0] {
                PatchRow::HunkHeader {
                    header, section, ..
                } => {
                    header
                        == (HunkHeader {
                            a_start: 1,
                            a_count: 1,
                            b_start: 1,
                            b_count: 1,
                        })
                        && section.is_empty()
                }
                _ => false,
            })
        );
        assert!(
            (match rows[3] {
                PatchRow::HunkHeader { header, .. } =>
                    header
                        == (HunkHeader {
                            a_start: 0,
                            a_count: 0,
                            b_start: 1,
                            b_count: 2
                        }),
                _ => false,
            })
        );
        assert!(matches!(rows[4], PatchRow::Add { new_line: 1, .. }));
        assert!(matches!(rows[5], PatchRow::Add { new_line: 2, .. }));
        assert!(
            (match rows[6] {
                PatchRow::HunkHeader { header, .. } =>
                    header
                        == (HunkHeader {
                            a_start: 1,
                            a_count: 2,
                            b_start: 0,
                            b_count: 0
                        }),
                _ => false,
            })
        );
        assert!(matches!(rows[7], PatchRow::Delete { old_line: 1, .. }));
        assert!(matches!(rows[8], PatchRow::Delete { old_line: 2, .. }));
        assert!(
            (match rows[9] {
                PatchRow::HunkHeader { section, .. } =>
                    span_eq(patch.as_bytes(), section, "fn tab()"),
                _ => false,
            })
        );
        assert!(
            (match rows[12] {
                PatchRow::HunkHeader { section, .. } =>
                    span_eq(patch.as_bytes(), section, "  indented"),
                _ => false,
            })
        );
        Ok(())
    });
}

#[test]
fn patch_rows_empty_preamble_binary_rename_malformed_header_truncation_and_no_trailing_newline() {
    rt::testing::check(|| {
        assert_eq!(collect_rows(b"").len() as u64, 0);
        let preamble = "From deadbeef\nSubject: hi\n@@ not a hunk @@\n@@ -1 +1 @@junk\n";
        let prows = collect_rows(preamble.as_bytes());
        assert_eq!(prows.len() as u64, 4);
        for &r in prows.iter() {
            assert!(matches!(r, PatchRow::Meta { .. }));
        }
        let meta_only = "diff --git a/old b/new\nold mode 100644\nnew mode 100755\nrename from old\nrename to new\nBinary files a/old and b/new differ\n";
        let mrows = collect_rows(meta_only.as_bytes());
        assert_eq!(mrows.len() as u64, 6);
        for &r in mrows.iter() {
            assert!(matches!(r, PatchRow::Meta { .. }));
        }
        // Truncated hunk ending at EOF without a trailing newline.
        let trunc_eof = "@@ -1,3 +1,2 @@\n-a\n+b";
        let trows = collect_rows(trunc_eof.as_bytes());
        assert_eq!(trows.len() as u64, 3);
        assert!(matches!(trows[1], PatchRow::Delete { old_line: 1, .. }));
        assert!(
            (match trows[2] {
                PatchRow::Add {
                    new_line,
                    text,
                    raw,
                } =>
                    new_line == 1
                        && span_eq(trunc_eof.as_bytes(), text, "b")
                        && span_eq(trunc_eof.as_bytes(), raw, "+b"),
                _ => false,
            })
        );
        // Truncated hunk interrupted when the remaining side cannot consume the line's tag.
        let trunc_mid = "@@ -1,1 +1,2 @@\n-a\n--- a/next\n+++ b/next\n@@ -1,2 +1,1 @@\n+b\n+++ b/after\n@@ -1,1 +1,1 @@\n-x\n+y\n+extra\n";
        let xrows = collect_rows(trunc_mid.as_bytes());
        assert_eq!(xrows.len() as u64, 11);
        assert!(matches!(xrows[2], PatchRow::OldFile { .. }));
        assert!(matches!(xrows[3], PatchRow::NewFile { .. }));
        assert!(matches!(xrows[6], PatchRow::NewFile { .. }));
        assert!(matches!(xrows[10], PatchRow::Meta { .. }));
        // Truncated hunk interrupted by next hunk header, diff --git, bare backslash, or blank when a side is spent.
        let trunc_other = "@@ -1,1 +1,1 @@\n@@ -2,1 +2,1 @@\n-a\n+b\n@@ -1,1 +1,1 @@\ndiff --git a/x b/x\n@@ -1,1 +1,1 @@\n\\\n@@ -1,1 +1,2 @@\n-a\n\n@@ -0,0 +0,0 @@\n-z\n";
        let urows = collect_rows(trunc_other.as_bytes());
        assert_eq!(urows.len() as u64, 13);
        assert!(matches!(urows[1], PatchRow::HunkHeader { .. }));
        assert!(matches!(urows[2], PatchRow::Delete { old_line: 2, .. }));
        assert!(matches!(urows[3], PatchRow::Add { new_line: 2, .. }));
        assert!(matches!(urows[5], PatchRow::Meta { .. }));
        assert!(matches!(urows[7], PatchRow::Meta { .. }));
        assert!(matches!(urows[10], PatchRow::Meta { .. }));
        assert!(matches!(urows[11], PatchRow::HunkHeader { .. }));
        assert!(matches!(urows[12], PatchRow::Meta { .. }));
        // Empty header labels (with and without trailing newline) and trailing space after @@.
        let empty_hdr = "--- \r\n+++ \n@@ -1 +1 @@ \n-a\n+b\n--- ";
        let ehrows = collect_rows(empty_hdr.as_bytes());
        assert_eq!(ehrows.len() as u64, 6);
        assert!(
            (match ehrows[0] {
                PatchRow::OldFile { label, .. } => label.is_empty(),
                _ => false,
            })
        );
        assert!(
            (match ehrows[1] {
                PatchRow::NewFile { label, .. } => label.is_empty(),
                _ => false,
            })
        );
        assert!(
            (match ehrows[2] {
                PatchRow::HunkHeader { section, .. } => section.is_empty(),
                _ => false,
            })
        );
        assert!(
            (match ehrows[5] {
                PatchRow::OldFile { label, .. } => label.is_empty(),
                _ => false,
            })
        );
        // Bare CR without LF at EOF is kept in text.
        let bare_cr = "@@ -1 +1 @@\n-a\r\n+b\r";
        let brows = collect_rows(bare_cr.as_bytes());
        assert_eq!(brows.len() as u64, 3);
        assert!(
            (match brows[1] {
                PatchRow::Delete { text, raw, .. } =>
                    span_eq(bare_cr.as_bytes(), text, "a")
                        && span_eq(bare_cr.as_bytes(), raw, "-a\r\n"),
                _ => false,
            })
        );
        assert!(
            (match brows[2] {
                PatchRow::Add { text, raw, .. } =>
                    span_eq(bare_cr.as_bytes(), text, "b\r")
                        && span_eq(bare_cr.as_bytes(), raw, "+b\r"),
                _ => false,
            })
        );
        Ok(())
    });
}

#[test]
fn patch_rows_crlf_endings_empty_lines_and_bare_empty_context_lines_never_underflow() {
    rt::testing::check(|| {
        let lf = collect_rows(b"\n");
        assert_eq!(lf.len() as u64, 1);
        assert!(
            (match lf[0] {
                PatchRow::Meta { text, raw } => text.is_empty() && raw.start == 0 && raw.end == 1,
                _ => false,
            })
        );
        let crlf = collect_rows(b"\r\n");
        assert_eq!(crlf.len() as u64, 1);
        assert!(
            (match crlf[0] {
                PatchRow::Meta { text, raw } => text.is_empty() && raw.start == 0 && raw.end == 2,
                _ => false,
            })
        );
        let patch = "--- a/f\r\n+++ b/f\r\n@@ -1,4 +1,4 @@ sec\r\n\r\n \r\n-\r\n+\r\n\n\r\n";
        let rows = collect_rows(patch.as_bytes());
        assert_eq!(rows.len() as u64, 9);
        assert!(
            (match rows[0] {
                PatchRow::OldFile { label, raw } =>
                    span_eq(patch.as_bytes(), label, "a/f")
                        && span_eq(patch.as_bytes(), raw, "--- a/f\r\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[2] {
                PatchRow::HunkHeader { section, raw, .. } =>
                    span_eq(patch.as_bytes(), section, "sec")
                        && span_eq(patch.as_bytes(), raw, "@@ -1,4 +1,4 @@ sec\r\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[3] {
                PatchRow::Context {
                    old_line,
                    new_line,
                    text,
                    raw,
                } =>
                    old_line == 1
                        && new_line == 1
                        && text.is_empty()
                        && span_eq(patch.as_bytes(), raw, "\r\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[4] {
                PatchRow::Context {
                    old_line,
                    new_line,
                    text,
                    raw,
                } =>
                    old_line == 2
                        && new_line == 2
                        && text.is_empty()
                        && span_eq(patch.as_bytes(), raw, " \r\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[5] {
                PatchRow::Delete {
                    old_line,
                    text,
                    raw,
                } => old_line == 3 && text.is_empty() && span_eq(patch.as_bytes(), raw, "-\r\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[6] {
                PatchRow::Add {
                    new_line,
                    text,
                    raw,
                } => new_line == 3 && text.is_empty() && span_eq(patch.as_bytes(), raw, "+\r\n"),
                _ => false,
            })
        );
        assert!(
            (match rows[7] {
                PatchRow::Context {
                    old_line,
                    new_line,
                    text,
                    raw,
                } =>
                    old_line == 4
                        && new_line == 4
                        && text.is_empty()
                        && span_eq(patch.as_bytes(), raw, "\n"),
                _ => false,
            })
        );
        // Trailing blank line outside the finished hunk is Meta.
        assert!(
            (match rows[8] {
                PatchRow::Meta { text, raw } =>
                    text.is_empty() && span_eq(patch.as_bytes(), raw, "\r\n"),
                _ => false,
            })
        );
        Ok(())
    });
}

#[test]
fn patch_rows_huge_hunk_headers_and_u64_max_line_numbers_never_trap() {
    rt::testing::check(|| {
        // 20-digit start exceeds hunk_header's 18-digit limit, so it yields Meta cleanly.
        let over = "@@ -18446744073709551615,2 +1,2 @@\n-a\n+b\n";
        let orows = collect_rows(over.as_bytes());
        assert_eq!(orows.len() as u64, 3);
        for &r in orows.iter() {
            assert!(matches!(r, PatchRow::Meta { .. }));
        }
        // 18-digit maximum accepted by hunk_header advances without error.
        let big = "@@ -999999999999999999,2 +999999999999999999,2 @@\n a\n-b\n+c\n";
        let brows = collect_rows(big.as_bytes());
        assert_eq!(brows.len() as u64, 4);
        assert!(matches!(
            brows[1],
            PatchRow::Context {
                old_line: 999999999999999999,
                new_line: 999999999999999999,
                ..
            }
        ));
        assert!(matches!(
            brows[2],
            PatchRow::Delete {
                old_line: 1000000000000000000,
                ..
            }
        ));
        assert!(matches!(
            brows[3],
            PatchRow::Add {
                new_line: 1000000000000000000,
                ..
            }
        ));
        // Direct saturation check at u64.MAX for Context, Delete, and Add.
        let body = " c\n-d\n+a\n";
        let mut cur = PatchRows {
            patch: body.as_bytes(),
            at: 0,
            a_line: u64::MAX,
            b_line: u64::MAX,
            a_rem: 2,
            b_rem: 2,
            last_target: NoNewlineTarget::Unknown,
        };
        assert!(matches!(
            cur.next(),
            Some(PatchRow::Context {
                old_line: 18446744073709551615,
                new_line: 18446744073709551615,
                ..
            })
        ));
        assert!(matches!(
            cur.next(),
            Some(PatchRow::Delete {
                old_line: 18446744073709551615,
                ..
            })
        ));
        assert!(matches!(
            cur.next(),
            Some(PatchRow::Add {
                new_line: 18446744073709551615,
                ..
            })
        ));
        assert!(matches!(cur.next(), None));
        Ok(())
    });
}

#[test]
fn patch_rows_copy_bookmark_span_helpers_and_format_unified_integration() {
    rt::testing::check(|| {
        let generated = format_unified(b"alpha\nbeta", b"alpha\ngamma", "a", "b", 1);
        let mut it = patch_rows(&generated);
        assert!(matches!(it.next(), Some(PatchRow::OldFile { .. })));
        let mut saved = it;
        assert!(matches!(it.next(), Some(PatchRow::NewFile { .. })));
        assert!(matches!(
            PatchRows::next(&mut saved),
            Some(PatchRow::NewFile { .. })
        ));
        let mut seen: u64 = 0;
        let mut rows = patch_rows(&generated);
        let mut added: u64 = 0;
        while let Some(row) = rows.next() {
            if let PatchRow::Add { new_line, text, .. } = row {
                assert_eq!(new_line, 2);
                assert!(text.slice(&generated) == b"gamma");
                added += 1;
            }
            seen += 1;
        }
        assert!(seen == 8 && added == 1);
        let empty = Span { start: 3, end: 3 };
        let inverted = Span { start: 5, end: 2 };
        let oob = Span { start: 1, end: 99 };
        assert!(empty.len() == 0 && empty.is_empty());
        assert!(inverted.len() == 0 && inverted.is_empty());
        assert_eq!(oob.slice(b"abc").len() as u64, 0);
        assert_eq!(inverted.slice(b"abc").len() as u64, 0);
        assert!(empty == (Span { start: 3, end: 3 }));
        assert!(rt::shown_text(&NoNewlineTarget::Add).contains("Add"));
        assert!(
            rt::shown_text(&PatchRow::Meta {
                text: empty,
                raw: empty
            })
            .contains("Meta")
        );
        Ok(())
    });
}

#[test]
fn patch_rows_iterates_a_multi_file_patch_with_zero_heap_allocations() {
    rt::testing::check(|| {
        let patch = "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,2 @@ fn a()\n keep\n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file\ndiff --git a/b b/b\n--- a/b\n+++ b/b\n@@ -1,1 +1,1 @@\r\n--- line\r\n+++ line\r\n";
        assert_eq!(count_rows_zero_alloc(patch.as_bytes()), 15);
        Ok(())
    });
}

#[test]
fn apply_unified_lazy_base_scanner_matches_64_byte_simd_boundaries_and_missing_newline_errors() {
    rt::testing::check(|| {
        let mut base = Bytes::new();
        for _ in 0..20u64 {
            rt::push_bytes(&mut base, "0123456789abcd\n".as_bytes());
        }
        rt::push_bytes(&mut base, "last_no_newline".as_bytes());
        let (p4, m4) = advance_lines_lazy(&base, 0, 4);
        assert!(p4 == 60 && m4 == 4);
        let (p_end, m_end) = advance_lines_lazy(&base, 0, 25);
        assert!(p_end == base.len() as u64 && m_end == 21);
        let mut want = Bytes::new();
        for i in 0..20u64 {
            if i == 15 {
                rt::push_bytes(&mut want, "REPLACED_LINE!\n".as_bytes());
            } else {
                rt::push_bytes(&mut want, "0123456789abcd\n".as_bytes());
            }
        }
        rt::push_bytes(&mut want, "last_no_newline".as_bytes());
        let patch = format_unified(&base, &want, "a", "b", 2);
        let got = match apply_unified(&base, &patch) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                Bytes::new()
            }
        };
        assert!(&got == &want);
        let oob_patch = "--- a\n+++ b\n@@ -25,1 +25,1 @@\n-x\n+y\n";
        let oob_ok = match 'try_9: {
            let _ = match apply_unified(&base, oob_patch.as_bytes()) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(PatchError::Mismatch(at)) => at == 2,
            Err(PatchError::NotAPatch | PatchError::BadHunk(..) | PatchError::MultiFile(..)) => {
                false
            }
        };
        assert!(oob_ok);
        let bad_nl =
            "--- a\n+++ b\n@@ -1,1 +1,1 @@\n-0123456789abcd\n\\ No newline at end of file\n+x\n";
        let bad_nl_ok = match 'try_10: {
            let _ = match apply_unified(&base, bad_nl.as_bytes()) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(PatchError::Mismatch(at)) => at == 3,
            Err(PatchError::NotAPatch | PatchError::BadHunk(..) | PatchError::MultiFile(..)) => {
                false
            }
        };
        assert!(bad_nl_ok);
        Ok(())
    });
}

#[test]
fn apply_unified_lazy_base_scanner_counts_unterminated_eof_line_on_exact_mod_64_blocks() {
    rt::testing::check(|| {
        let base64 = "a\nb\nc\nxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
        assert_eq!(base64.len() as u64, 64);
        let (p64_4, m64_4) = advance_lines_lazy(base64.as_bytes(), 0, 4);
        assert!(p64_4 == 64 && m64_4 == 4);
        let (p64_5, m64_5) = advance_lines_lazy(base64.as_bytes(), 0, 5);
        assert!(p64_5 == 64 && m64_5 == 4);
        let (p64_end, m64_end) = advance_lines_lazy(base64.as_bytes(), 64, 4);
        assert!(p64_end == 64 && m64_end == 0);
        let noop = match apply_unified(base64.as_bytes(), b"@@ -4,0 +4,0 @@\n") {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                Bytes::new()
            }
        };
        assert!(&noop == base64.as_bytes());
        let bad64 = match 'try_11: {
            let _ = match apply_unified(base64.as_bytes(), b"@@ -4,0 +5,1 @@\n+x\n") {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(PatchError::BadHunk(at)) => at == 1,
            Err(PatchError::NotAPatch | PatchError::Mismatch(..) | PatchError::MultiFile(..)) => {
                false
            }
        };
        assert!(bad64);
        let base64_nl = "a\nb\nc\nxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n";
        assert_eq!(base64_nl.len() as u64, 64);
        let (pnl_4, mnl_4) = advance_lines_lazy(base64_nl.as_bytes(), 0, 4);
        assert!(pnl_4 == 64 && mnl_4 == 4);
        let (pnl_5, mnl_5) = advance_lines_lazy(base64_nl.as_bytes(), 0, 5);
        assert!(pnl_5 == 64 && mnl_5 == 4);
        let appended = match apply_unified(base64_nl.as_bytes(), b"@@ -4,0 +5,1 @@\n+x\n") {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                Bytes::new()
            }
        };
        assert!(
            &appended == b"a\nb\nc\nxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\nx\n"
        );
        let base128 = "a\nb\nc\nxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
        assert_eq!(base128.len() as u64, 128);
        let (p128_4, m128_4) = advance_lines_lazy(base128.as_bytes(), 0, 4);
        assert!(p128_4 == 128 && m128_4 == 4);
        let (p128_5, m128_5) = advance_lines_lazy(base128.as_bytes(), 0, 5);
        assert!(p128_5 == 128 && m128_5 == 4);
        let noop128 = match apply_unified(base128.as_bytes(), b"@@ -4,0 +4,0 @@\n") {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                Bytes::new()
            }
        };
        assert!(&noop128 == base128.as_bytes());
        let bad128 = match 'try_12: {
            let _ = match apply_unified(base128.as_bytes(), b"@@ -4,0 +5,1 @@\n+x\n") {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(PatchError::BadHunk(at)) => at == 1,
            Err(PatchError::NotAPatch | PatchError::Mismatch(..) | PatchError::MultiFile(..)) => {
                false
            }
        };
        assert!(bad128);
        Ok(())
    });
}
