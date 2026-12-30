//! `pkg/diff/patch_crlf_tests.blood`.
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
#[allow(unused_imports)]
use crate::tests_patch::*;
use crate::*;

#[test]
fn apply_unified_accepts_bare_crlf_blank_context_lines_and_rejects_mismatched_endings() {
    rt::testing::check(|| {
        let cases = [
            (
                Str::lit("mid"),
                Str::lit("a\r\n\r\nb\r\n"),
                Str::lit("@@ -1,3 +1,3 @@\r\n a\r\n\r\n-b\r\n+c\r\n"),
                Str::lit("a\r\n\r\nc\r\n"),
            ),
            (
                Str::lit("lead"),
                Str::lit("\r\nb\r\n"),
                Str::lit("@@ -1,2 +1,2 @@\r\n\r\n-b\r\n+c\r\n"),
                Str::lit("\r\nc\r\n"),
            ),
            (
                Str::lit("tail"),
                Str::lit("a\r\n\r\n"),
                Str::lit("@@ -1,2 +1,2 @@\r\n-a\r\n+c\r\n\r\n"),
                Str::lit("c\r\n\r\n"),
            ),
            (
                Str::lit("after"),
                Str::lit("a\r\n"),
                Str::lit("@@ -1 +1 @@\r\n-a\r\n+b\r\n\r\n  prose\r\n"),
                Str::lit("b\r\n"),
            ),
        ];
        for (tag, base, patch, want) in cases.iter() {
            check_ok_limits(tag, base.as_bytes(), patch.as_bytes(), want.as_bytes())?;
        }
        let lf_patch = "@@ -1,3 +1,3 @@\n a\n\r\n-b\n+c\n";
        check_err_limits(
            "lf base",
            b"a\n\nb\n",
            lf_patch.as_bytes(),
            PatchError::Mismatch(2),
        );
        let nonl_patch = "@@ -1 +1 @@\r\n\r\n\\ No newline at end of file\r\n";
        check_err_limits(
            "no nl",
            b"\r\n",
            nonl_patch.as_bytes(),
            PatchError::BadHunk(1),
        );
        let cr_patch = "@@ -1,2 +1,2 @@\r\n\rx\r\n-a\r\n+b\r\n";
        check_err_limits(
            "cr text",
            b"a\r\n",
            cr_patch.as_bytes(),
            PatchError::BadHunk(1),
        );
        let eof_patch = "@@ -1,2 +1,2 @@\r\n-a\r\n+b\r\n\r";
        check_err_limits(
            "bare cr eof",
            b"a\r\n",
            eof_patch.as_bytes(),
            PatchError::BadHunk(3),
        );
        Ok(())
    });
}

#[test]
fn apply_unified_round_trips_crlf_patches_with_stripped_blank_context_spaces() {
    rt::testing::prop(
        "diff.apply_unified round-trips CRLF patches with stripped blank context spaces",
        Some(0),
        64,
        || {
            let pool: [Str; 4] = [
                Str::new(),
                Str::lit("alpha"),
                Str::lit("beta"),
                Str::lit("gamma"),
            ];
            let mut a: Vec<u8> = Vec::new();
            let mut b: Vec<u8> = Vec::new();
            // Anchor one shared blank context line beside a guaranteed change so no trial is vacuous.
            a.extend_from_slice(b"\r\nold_anchor\r\n");
            b.extend_from_slice(b"\r\nnew_anchor\r\n");
            let na = rt::testing::Gen::below(10);
            let nb = rt::testing::Gen::below(10);
            for _ in 0..na {
                a.extend_from_slice(pool[rt::testing::Gen::below(4) as usize].as_bytes());
                a.extend_from_slice(b"\r\n");
            }
            for _ in 0..nb {
                b.extend_from_slice(pool[rt::testing::Gen::below(4) as usize].as_bytes());
                b.extend_from_slice(b"\r\n");
            }
            let raw = format_unified(&a, &b, "a/f", "b/f", 3);
            let orig = rt::text::from_utf8_lossy(&raw);
            let mut stripped = orig.clone();
            while stripped.contains("\n \r\n") {
                stripped = rt::text::replace(&stripped, "\n \r\n", "\n\r\n");
            }
            assert!(stripped != orig);
            let got = apply_unified(&a, stripped.as_bytes())?;
            assert!(&got == &b);
            Ok(())
        },
    );
}
