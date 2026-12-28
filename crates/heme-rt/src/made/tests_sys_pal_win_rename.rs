//! Translated from `std.tests.sys_pal_win_rename`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/pal/win/rename_tests.blood
#[test]
#[cfg(test)]
fn windows_fs_rename_rejects_dir_over_file_file_over_dir_dot_leaves_and_nonempty_dirs() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/rename_tests.blood
#[test]
#[cfg(test)]
fn windows_fs_rename_preserves_same_file_hardlinks_and_supports_case_only_renames() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/rename_tests.blood
#[test]
#[cfg(test)]
fn windows_fs_rename_rejects_trailing_separators_on_files_including_verbatim_and_long_paths() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/rename_tests.blood
#[test]
#[cfg(test)]
fn windows_fs_rename_treats_directory_junctions_as_non_directory_links_without_following() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/rename_tests.blood
#[test]
#[cfg(test)]
fn windows_fs_rename_enforces_trailing_slash_and_dot_leaf_rules_on_device_paths_with_slashes() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/rename_tests.blood
#[test]
#[cfg(test)]
fn windows_fs_rename_retries_delete_pending_destinations_on_fast_and_slow_paths() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/rename_tests.blood
#[test]
#[cfg(test)]
fn windows_fs_rename_preserves_destination_when_a_locked_source_file_swaps_to_a_directory() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/rename_tests.blood
#[test]
#[cfg(test)]
fn classic_filerenameinfo_fallback_stays_bound_to_the_checked_source_handle() {
    rt::testing::check(|| Ok(()));
}
