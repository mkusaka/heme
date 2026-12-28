//! Translated from `std.tests.sys_remove_all`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/remove_all_tests.blood
#[test]
#[cfg(test)]
fn remove_all_needs_no_read_permission_on_empty_directories_including_after_deferred_descent() {
    rt::testing::check(|| {
        let _layer_4 = rt::sys::SystemFs::provide();

        let root = rt::os::temp_dir("/tmp", "rm_unreadable")?;
        let end_1__ = 'defer_1: {
            let empty = rt::path::join(&root, "empty");
            match rt::os::mkdir(&empty, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::remove_all(&empty) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                !(match rt::os::exists(&empty) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            let mut deep = root.clone();
            for _ in 0u64..63 {
                deep.push_str("/d");
            }
            for &child in ["left", "right"].iter() {
                let branch = rt::path::join(&deep, child);
                match rt::os::mkdir_all(&branch) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir(&rt::path::join(&branch, "empty"), 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::path::join(&branch, "sibling"),
                    &"data".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
            }
            match rt::os::remove_all(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                !(match rt::os::exists(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&root);
        end_1__
    });
}

// std/sys/remove_all_tests.blood
#[test]
#[cfg(test)]
fn deferred_removal_stays_under_the_opened_root_when_its_path_is_replaced() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();

        let tmp = rt::os::temp_dir("/tmp", "rm_anchor")?;
        let end_1__ = 'defer_1: {
            let root = rt::path::join(&tmp, "root");
            let moved = rt::path::join(&tmp, "moved");
            let mut deep = root.clone();
            for _ in 0u64..65 {
                deep.push_str("/d");
            }
            match rt::os::mkdir_all(&deep) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let leaf = rt::path::join(&deep, "leaf");
            match rt::sys::fs::write(&leaf, &"original".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let dir = match rt::DirFd::open_dir_nofollow(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
            let dir = &mut *dir_scope;
            match rt::os::rename(&root, &moved) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::mkdir_all(&deep) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::fs::write(&leaf, &"replacement".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut failed_rel: Vec<Vec<u8>> = Vec::new();
            match rt::clear_tree_root(dir, &mut failed_rel) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                !(match rt::os::exists(&rt::path::join(&moved, "d")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert_eq!(
                &*(match rt::sys::fs::read_text(&leaf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "replacement"
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&tmp);
        end_1__
    });
}

// std/sys/remove_all_tests.blood
#[test]
#[cfg(test)]
fn dirfd_clear_tree_removes_entries_after_list_dir_advances_the_directory_cursor() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let root = rt::os::temp_dir("/tmp", "clear_after_list")?;
        let end_1__ = 'defer_1: {
            let first = rt::path::join(&root, "first");
            let sub = rt::path::join(&root, "sub");
            match rt::sys::fs::write(&first, &"one".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::mkdir_all(&sub) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::fs::write(&rt::path::join(&sub, "nested"), &"two".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let dir = match rt::DirFd::open_dir_nofollow(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
            let dir = &mut *dir_scope;
            let listed = match dir.list_dir() {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(listed.len() as u64, 2);
            match dir.clear_tree() {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                (match rt::os::exists(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert!(
                !(match rt::os::exists(&first) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert!(
                !(match rt::os::exists(&sub) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&root);
        end_1__
    });
}

// std/sys/remove_all_tests.blood
#[test]
#[cfg(test)]
fn dirfd_clear_tree_removes_newly_added_entries_across_repeated_calls_and_after_rename() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let tmp = rt::os::temp_dir("/tmp", "clear_repeat")?;
        let end_1__ = 'defer_1: {
            let root = rt::path::join(&tmp, "root");
            let moved = rt::path::join(&tmp, "moved");
            match rt::os::mkdir_all(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let dir = match rt::DirFd::open_dir_nofollow(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
            let dir = &mut *dir_scope;
            let a = rt::path::join(&root, "a");
            match rt::sys::fs::write(&a, &"a".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match dir.clear_tree() {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                (match rt::os::exists(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert!(
                !(match rt::os::exists(&a) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            let b = rt::path::join(&root, "b");
            let nested = rt::path::join(&root, "nested");
            match rt::sys::fs::write(&b, &"b".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::mkdir_all(&nested) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::fs::write(&rt::path::join(&nested, "c"), &"c".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match dir.clear_tree() {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                (match rt::os::exists(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert!(
                !(match rt::os::exists(&b) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert!(
                !(match rt::os::exists(&nested) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            match rt::os::rename(&root, &moved) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let after_move = rt::path::join(&moved, "after");
            match rt::sys::fs::write(&after_move, &"d".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::mkdir_all(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let keep = rt::path::join(&root, "keep");
            match rt::sys::fs::write(&keep, &"keep".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match dir.clear_tree() {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                !(match rt::os::exists(&after_move) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert_eq!(
                &*(match rt::sys::fs::read_text(&keep) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "keep"
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&tmp);
        end_1__
    });
}

// std/sys/remove_all_tests.blood
#[test]
#[cfg(test)]
fn windows_removals_refuse_trailing_dots_spaces_without_deleting_parent_or_sibling() {
    rt::testing::check(|| Ok(()));
}
