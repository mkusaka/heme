//! `pkg/walk/ignore_leaf_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bulk::*;
#[allow(unused_imports)]
use crate::tests_walk::*;

#[test]
fn leaf_of_bytes_in_collapses_posix_multi_slash_roots_to_a_single_slash() {
rt::testing::check(|| {
assert!(leaf_of_bytes_in(b"/", PathFlavor::Posix) == b"/");
assert!(leaf_of_bytes_in(b"//", PathFlavor::Posix) == b"/");
assert!(leaf_of_bytes_in(b"///", PathFlavor::Posix) == b"/");
assert!(leaf_of_bytes_in(b"/dir/file///", PathFlavor::Posix) == b"file");
assert!(leaf_of_bytes_in(b"file/", PathFlavor::Posix) == b"file");
assert!(leaf_of_bytes_in(b"", PathFlavor::Posix) == b"");
assert!(leaf_of_bytes_in(b"C:\\\\", PathFlavor::Windows) == b"C:\\");
assert!(leaf_of_bytes_in(b"\\\\server\\share\\", PathFlavor::Windows) == b"\\\\server\\share");
assert!(leaf_of_bytes_in(b"C:\\dir\\", PathFlavor::Windows) == b"dir");
Ok(())
});
}

#[test]
fn leaf_of_bytes_in_handles_windows_driverel_paths_with_and_without_separators() {
rt::testing::check(|| {
assert!(leaf_of_bytes_in(b"C:", PathFlavor::Windows) == b"C:");
assert!(leaf_of_bytes_in(b"c:", PathFlavor::Windows) == b"c:");
assert!(leaf_of_bytes_in(b"C:foo", PathFlavor::Windows) == b"foo");
assert!(leaf_of_bytes_in(b"c:foo", PathFlavor::Windows) == b"foo");
assert!(leaf_of_bytes_in(b"C:.hidden", PathFlavor::Windows) == b".hidden");
assert!(leaf_of_bytes_in(b"C:foo\\", PathFlavor::Windows) == b"foo");
assert!(leaf_of_bytes_in(b"C:foo\\\\", PathFlavor::Windows) == b"foo");
assert!(leaf_of_bytes_in(b"C:foo/", PathFlavor::Windows) == b"foo");
assert!(leaf_of_bytes_in(b"C:foo\\bar", PathFlavor::Windows) == b"bar");
assert!(leaf_of_bytes_in(b"C:foo\\bar\\\\", PathFlavor::Windows) == b"bar");
assert!(leaf_of_bytes_in(b"C:foo/bar/", PathFlavor::Windows) == b"bar");
// POSIX treats C:foo as a literal filename.
assert!(leaf_of_bytes_in(b"C:foo", PathFlavor::Posix) == b"C:foo");
Ok(())
});
}

#[test]
fn ignore_and_entryscratch_keep_rules_and_scratch_buffers_aligned_across_rewind_and_reuse() {
rt::testing::check(|| {
let mut ig: Ignore = Ignore::empty();
assert!(!ig.has_any_rules() && ig.rules.is_empty());
ig.add("", "*.log\n!keep.log\n");
let snap = ig.mark();
ig.add("sub", "secret.txt\n");
assert!(ig.has_any_rules() && ig.bases.len() == 2 && ig.rules.len() == 3);
let mut scratch: EntryScratch = EntryScratch::new();
assert!(matches!(ignore_verdict_entry(&ig, b"sub", b"secret.txt", EntryKind::File, &mut scratch, rt::path::host_flavor()), Some(true)));
scratch.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"sub", b"keep.log", EntryKind::File, &mut scratch, rt::path::host_flavor()), Some(false)));
scratch.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"sub", b"drop.log", EntryKind::File, &mut scratch, rt::path::host_flavor()), Some(true)));
ig.rewind(snap);
assert!(ig.bases.len() == 1 && ig.rules.len() == 2);
scratch.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"sub", b"secret.txt", EntryKind::File, &mut scratch, rt::path::host_flavor()), None));
Ok(())
});
}
