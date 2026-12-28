//! Translated from `std.tests.sys_fs_tree`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/tree_tests.blood
#[test]
#[cfg(test)]
fn fs_remove_tree_names_the_failing_entry_instead_of_the_top_directory() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();

        let root = rt::os::temp_dir("/tmp", "rm_tree_err_path")?;
        let end_1__ = 'defer_1: {
            if rt::os::current_euid() != Some(0) {
                let shut = rt::path::join(&root, "shut");
                let keep = rt::path::join(&shut, "keep");
                match rt::os::mkdir_all(&shut) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(&keep, &"x".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let dfd = match rt::DirFd::open_dir_nofollow(&shut) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                    rt::Flow::Value({
                        match rt::os::fchmod(dfd.raw_fd(), 365) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        };
                        let Err(leaf_err) = rt::sys::fs::remove_tree(&rt::text(&[&root, &"/"]))
                        else {
                            assert!(false);
                            break 'defer_2 rt::Flow::Return(Ok(()));
                        };
                        assert!(matches!(leaf_err.kind, IoKind::Denied));
                        assert_eq!(&*leaf_err.path, &*keep);
                        match rt::os::fchmod(dfd.raw_fd(), 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        };
                        let Err(dir_err) = rt::sys::fs::remove_tree(&root) else {
                            assert!(false);
                            break 'defer_2 rt::Flow::Return(Ok(()));
                        };
                        assert!(matches!(dir_err.kind, IoKind::Denied));
                        assert_eq!(&*dir_err.path, &*shut);
                    })
                };
                {
                    let _ = rt::os::fchmod(dfd.raw_fd(), 493);
                    rt::DirFd::close_quiet(dfd);
                }
                match end_2__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => break 'defer_1 v,
                }
            };
            Ok(())
        };
        let _ = rt::os::remove_all(&root);
        end_1__
    });
}

// std/sys/fs/tree_tests.blood
#[test]
#[cfg(test)]
fn remove_tree_error_path_in_preserves_root_failures_and_escapes_non_utf_8_leaves() {
    rt::testing::check(|| {
        let empty: Vec<Vec<u8>> = Vec::new();
        assert_eq!(
            &*rt::remove_tree_error_path_in(PathFlavor::Posix, "t/", &empty),
            "t/"
        );
        let nested: Vec<Vec<u8>> = vec![b"shut".to_vec(), b"keep".to_vec()];
        assert_eq!(
            &*rt::remove_tree_error_path_in(PathFlavor::Posix, "t///", &nested),
            "t/shut/keep"
        );
        assert_eq!(
            &*rt::remove_tree_error_path_in(PathFlavor::Windows, "C:\\t\\\\", &nested),
            "C:\\t\\shut\\keep"
        );
        let bad: Vec<Vec<u8>> = vec![vec![98, 97, 100, 0xff]];
        assert_eq!(
            &*rt::remove_tree_error_path_in(PathFlavor::Posix, "t", &bad),
            "t/bad\\xff"
        );
        let surr: Vec<Vec<u8>> = vec![vec![0xed, 0xa0, 0x80]];
        assert_eq!(
            &*rt::remove_tree_error_path_in(PathFlavor::Windows, "C:\\t", &surr),
            "C:\\t\\\\xed\\xa0\\x80"
        );
        Ok(())
    });
}
