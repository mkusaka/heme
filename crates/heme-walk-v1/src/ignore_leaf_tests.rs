//! Blood's `pkg/walk/ignore_leaf_tests.blood`, test by test. `docs/tools/heme-walk.md` lists what
//! has no counterpart here.

use crate::EntryKind;
use crate::glob::EntryScratch;
use crate::ignore::Ignore;
use crate::walk::paths::leaf_of_bytes;

/// leaf_of_bytes_in collapses POSIX multi-slash roots to a single slash
#[test]
fn leaf_of_bytes_in_collapses_posix_multi_slash_roots_to_a_single_slash() {
    assert_eq!(leaf_of_bytes(b"/"), b"/");
    assert_eq!(leaf_of_bytes(b"//"), b"/");
    assert_eq!(leaf_of_bytes(b"///"), b"/");
    assert_eq!(leaf_of_bytes(b"/dir/file///"), b"file");
    assert_eq!(leaf_of_bytes(b"file/"), b"file");
    assert_eq!(leaf_of_bytes(b""), b"");
}

/// Ignore and EntryScratch keep rules and scratch buffers aligned across rewind and reuse
#[test]
fn ignore_and_entryscratch_keep_rules_and_scratch_buffers_aligned_across_rewind_and_reuse() {
    let mut ig = Ignore::empty();
    assert!(!ig.has_any_rules() && ig.rules.is_empty());
    ig.add("", "*.log\n!keep.log\n");
    let snap = ig.mark();
    ig.add("sub", "secret.txt\n");
    assert!(ig.has_any_rules() && ig.bases.len() == 2 && ig.rules.len() == 3);

    let mut scratch = EntryScratch::new();
    assert!(ig.verdict_entry(b"sub", b"secret.txt", EntryKind::File, &mut scratch) == Some(true));
    scratch.reset();
    assert!(ig.verdict_entry(b"sub", b"keep.log", EntryKind::File, &mut scratch) == Some(false));
    scratch.reset();
    assert!(ig.verdict_entry(b"sub", b"drop.log", EntryKind::File, &mut scratch) == Some(true));

    ig.rewind(snap);
    assert!(ig.bases.len() == 1 && ig.rules.len() == 2);
    scratch.reset();
    assert!(
        ig.verdict_entry(b"sub", b"secret.txt", EntryKind::File, &mut scratch)
            .is_none()
    );
}

/// leaf_of_bytes_in handles Windows DriveRel paths with and without separators
#[test]
fn leaf_of_bytes_in_handles_windows_driverel_paths_with_and_without_separators() {
    // POSIX treats C:foo as a file name.
    assert_eq!(leaf_of_bytes(b"C:foo"), b"C:foo");
}
