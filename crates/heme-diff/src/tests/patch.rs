//! `patch_tests.blood`, as far as it is about applying a patch.
use super::*;
use crate::patch::{Refusal, apply};

#[test]
fn apply_unified_base_scanner_matches_64_byte_simd_boundaries_and_missing_newline_errors() {
    let line = "0123456789abcd\n";
    let base = line.repeat(20) + "last_no_newline";
    let want = line.repeat(15) + "REPLACED_LINE!\n" + &line.repeat(4) + "last_no_newline";
    let (base, want) = (base.as_bytes(), want.as_bytes());
    assert_eq!(
        apply(base, &unified(base, want, "a", "b", 2)).unwrap(),
        want
    );
    let outside = b"--- a\n+++ b\n@@ -25,1 +25,1 @@\n-x\n+y\n";
    assert_eq!(apply(base, outside), Err(Refusal::Mismatch));
    let unterminated =
        b"--- a\n+++ b\n@@ -1,1 +1,1 @@\n-0123456789abcd\n\\ No newline at end of file\n+x\n";
    assert_eq!(apply(base, unterminated), Err(Refusal::Mismatch));
}

#[test]
fn apply_unified_base_scanner_counts_unterminated_eof_line_on_exact_mod_64_blocks() {
    for len in [64, 128] {
        let base = "a\nb\nc\n".to_string() + &"x".repeat(len - 6);
        let base = base.as_bytes();
        assert_eq!(base.len(), len);
        assert_eq!(apply(base, b"@@ -4,0 +4,0 @@\n").unwrap(), base);
        assert_eq!(apply(base, b"@@ -4,0 +5,1 @@\n+x\n"), Err(Refusal::Bad));
        // One line further there is nothing to copy.
        assert_eq!(apply(base, b"@@ -5,0 +5,0 @@\n"), Err(Refusal::Mismatch));
    }
    let base = "a\nb\nc\n".to_string() + &"x".repeat(57) + "\n";
    assert_eq!(base.len(), 64);
    let got = apply(base.as_bytes(), b"@@ -4,0 +5,1 @@\n+x\n").unwrap();
    assert_eq!(got, (base + "x\n").as_bytes());
}
