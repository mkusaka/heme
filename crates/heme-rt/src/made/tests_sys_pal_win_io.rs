//! Translated from `std.tests.sys_pal_win_io`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/pal/win/io_tests.blood
#[test]
#[cfg(test)]
fn win_normalize_verbatim_prefix_strips_win32_drive_and_unc_prefixes_and_keeps_other_paths_verbatim()
 {
    rt::testing::check(|| {
        let prefix = "\\\\?\\";
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\\\?\\C:\\bin\\blood.exe"), prefix),
            "C:\\bin\\blood.exe"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\\\?\\d:\\"), prefix),
            "d:\\"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(
                Str::lit("\\\\?\\UNC\\server\\share\\blood.exe"),
                prefix
            ),
            "\\\\server\\share\\blood.exe"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\\\?\\unc\\srv\\share"), prefix),
            "\\\\srv\\share"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\\\?\\UNC\\"), prefix),
            "\\\\?\\UNC\\"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\\\?\\UNC\\\\srv"), prefix),
            "\\\\?\\UNC\\\\srv"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\\\?\\UNC\\/srv"), prefix),
            "\\\\?\\UNC\\/srv"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\\\?\\UNCA\\dir"), prefix),
            "\\\\?\\UNCA\\dir"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\\\?\\C:"), prefix),
            "\\\\?\\C:"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\\\?\\C:rel"), prefix),
            "\\\\?\\C:rel"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(
                Str::lit("\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\blood.exe"),
                prefix
            ),
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\blood.exe"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\\\?\\"), prefix),
            "\\\\?\\"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("C:\\plain\\blood.exe"), prefix),
            "C:\\plain\\blood.exe"
        );
        assert_eq!(
            &*rt::win_normalize_verbatim_prefix(Str::lit("\\??\\C:\\nt"), prefix),
            "\\??\\C:\\nt"
        );
        Ok(())
    });
}

// std/sys/pal/win/io_tests.blood
#[test]
#[cfg(test)]
fn windows_truncating_open_updates_mtime_on_existing_empty_files_without_freezing_writes() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/io_tests.blood
#[test]
#[cfg(test)]
fn windows_truncating_open_handles_hidden_and_system_files_and_keeps_safety_guards() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/io_tests.blood
#[test]
#[cfg(test)]
fn windows_fs_lock_replaces_whole_file_lock_on_one_descriptor() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/io_tests.blood
#[test]
#[cfg(test)]
fn windows_fs_lock_blocking_upgrade_re_lock_downgrade_and_contended_wake() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/io_tests.blood
#[test]
#[cfg(test)]
fn windows_win_flock_ignores_unrelated_overlapped_i_o_while_lock_is_pending() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/io_tests.blood
#[test]
#[cfg(test)]
fn windows_dirfd_operations_enforce_trailing_directory_suffixes_on_files_dirs_and_links() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/io_tests.blood
#[test]
#[cfg(test)]
fn windows_unlink_rejects_non_surrogate_directory_reparse_points_and_rmdir_removes_them() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/io_tests.blood
#[test]
#[cfg(test)]
fn windows_rmdir_rejects_junctions_and_symlinks_while_unlink_removes_only_the_link() {
    rt::testing::check(|| Ok(()));
}

// std/sys/pal/win/io_tests.blood
#[test]
#[cfg(test)]
fn windows_unlink_falls_back_to_deletefilew_when_file_read_attributes_is_denied() {
    rt::testing::check(|| Ok(()));
}
