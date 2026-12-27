//! Translated from `std.tests.os`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os_tests.blood
#[test]
#[cfg(test)]
fn shell_quote_wraps_plain_empty_single_quoted_space_dollar_and_newline_inputs() {
    rt::testing::check(|| {
        assert_eq!(&*rt::os::shell_quote(""), "''");
        assert_eq!(&*rt::os::shell_quote("plain"), "'plain'");
        assert_eq!(&*rt::os::shell_quote("'"), "''\\'''");
        assert_eq!(&*rt::os::shell_quote("''"), "''\\'''\\'''");
        assert_eq!(&*rt::os::shell_quote("a'b"), "'a'\\''b'");
        assert_eq!(&*rt::os::shell_quote("'a'"), "''\\''a'\\'''");
        assert_eq!(
            &*rt::os::shell_quote("hello world\tfoo"),
            "'hello world\tfoo'"
        );
        assert_eq!(
            &*rt::os::shell_quote("$HOME $(id) `uname` \"q\" \\x ; | &"),
            "'$HOME $(id) `uname` \"q\" \\x ; | &'"
        );
        assert_eq!(&*rt::os::shell_quote("line1\nline2\n"), "'line1\nline2\n'");
        assert_eq!(
            &*rt::os::shell_quote("café 'naïve'"),
            "'café '\\''naïve'\\'''"
        );
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn shell_quote_stays_const_evaluable_and_single_allocation_for_plain_and_single_quote_inputs() {
    rt::testing::check(|| {
        assert_eq!(&*(*rt::os_tests::SHELL_QUOTE_EMPTY_CONST), "''");
        assert_eq!(
            &*(*rt::os_tests::SHELL_QUOTE_PLAIN_CONST),
            "'1234567890123456789012345'"
        );
        assert_eq!(
            &*(*rt::os_tests::SHELL_QUOTE_ESCAPED_CONST),
            "'café '\\''naïve'\\'' 0123456789 '\\''end'\\'''"
        );
        assert_eq!(&*rt::os_tests::shell_quote_empty_budget(""), "''");
        let long_plain = rt::text::repeat("a", 55);
        assert_eq!(
            &*rt::os_tests::shell_quote_single_alloc_budget(&long_plain),
            &*rt::text(&[&"'", &long_plain, &"'"])
        );
        let long_one_quote =
            rt::text(&[&rt::text::repeat("a", 25), &"'", &rt::text::repeat("b", 25)]);
        assert_eq!(
            &*rt::os_tests::shell_quote_single_alloc_budget(&long_one_quote),
            &*rt::text(&[
                &"'",
                &rt::text::repeat("a", 25),
                &"'\\''",
                &rt::text::repeat("b", 25),
                &"'"
            ])
        );
        let many_quotes = rt::text::repeat("'", 12);
        assert_eq!(
            &*rt::os::shell_quote(&many_quotes),
            &*rt::text(&[&"'", &rt::text::repeat("'\\''", 12), &"'"])
        );
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn shell_quote_roundtrips_verbatim_through_bin_sh() {
    rt::testing::check(|| {
        let cases: Vec<Str> = vec![
            Str::new(),
            Str::lit("plain"),
            Str::lit("'"),
            Str::lit("''"),
            Str::lit("a'b'c"),
            Str::lit("two words\tand tab"),
            Str::lit("$HOME $(id) `false` \"double\" \\slash ; | & > <"),
            Str::lit("first\nsecond\nthird"),
            Str::lit("café 'naïve'"),
        ];
        for want in cases.iter() {
            let mut cmd: Command = rt::sys::command("/bin/sh");
            rt::sys::arg(&mut cmd, "-c");
            rt::sys::arg(
                &mut cmd,
                &rt::text(&[&"printf '%s' ", &rt::os::shell_quote(want)]),
            );
            let outs: Vec<Output> = {
                let _layer_2 = rt::sys::SystemProcess::provide();

                rt::sys::run_batch(&vec![cmd], 1)?
            };
            assert_eq!(outs.len() as u64, 1);
            assert!(matches!(outs[0].status, Exit::Code(0)));
            assert_eq!(&*outs[0].stdout, AsRef::<str>::as_ref(&want));
        }
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn dirfd_open_dir_open_dir_at_open_file_at_set_fd_cloexec_and_read_files() {
    rt::testing::check(|| {
        let tmp: Str = rt::os::temp_dir("/tmp", "b2_dirfd")?;
        let end_1__ = 'defer_1: {
            let sub_path: Str = rt::path::join(&tmp, "sub");
            match rt::os::mkdir_all(&sub_path) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let top_file: Str = rt::path::join(&tmp, "top.txt");
            let sub_file: Str = rt::path::join(&sub_path, "nested.txt");
            match rt::os_tests::write_file(&top_file, "hello dirfd") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os_tests::write_file(&sub_file, "nested payload") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let root: DirFd = match rt::DirFd::open_dir(&tmp) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut root_scope = Scoped::new(root, rt::DirFd::close_quiet);
            let root = &mut *root_scope;
            assert!(root.raw_fd() >= 0);
            assert!(
                (match rt::os_tests::fd_is_cloexec(root.raw_fd()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            let top_fd: Fd = match root.open_file_at("top.txt") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let top_cloexec: bool = match rt::os_tests::fd_is_cloexec(top_fd.raw) {
                Ok(v) => v,
                Err(Errno { code }) => {
                    rt::os::close_quiet(top_fd);
                    break 'defer_1 Err(Errno { code }.into());
                }
            };
            let mut top_buf: Bytes = Bytes::with_capacity(32);
            let top_n: u64 = match rt::bytes::bytes_::read_from_fd(&mut top_buf, top_fd, 32) {
                Ok(v) => v,
                Err(Errno { code }) => {
                    rt::os::close_quiet(top_fd);
                    break 'defer_1 Err(Errno { code }.into());
                }
            };
            match rt::os::close(top_fd) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(top_cloexec);
            assert_eq!(top_n, 11);
            assert_eq!(
                &*(match bytes_to_str(&top_buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "hello dirfd"
            );
            let sub: DirFd = match root.open_dir_at("sub") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let sub_cloexec: bool = match rt::os_tests::fd_is_cloexec(sub.raw_fd()) {
                Ok(v) => v,
                Err(Errno { code }) => {
                    rt::DirFd::close_quiet(sub);
                    break 'defer_1 Err(Errno { code }.into());
                }
            };
            let sub_fd: Fd = match sub.open_file_at("nested.txt") {
                Ok(v) => v,
                Err(Errno { code }) => {
                    rt::DirFd::close_quiet(sub);
                    break 'defer_1 Err(Errno { code }.into());
                }
            };
            let sub_fd_cloexec: bool = match rt::os_tests::fd_is_cloexec(sub_fd.raw) {
                Ok(v) => v,
                Err(Errno { code }) => {
                    rt::os::close_quiet(sub_fd);
                    rt::DirFd::close_quiet(sub);
                    break 'defer_1 Err(Errno { code }.into());
                }
            };
            let mut sub_buf: Bytes = Bytes::with_capacity(32);
            let sub_n: u64 = match rt::bytes::bytes_::read_from_fd(&mut sub_buf, sub_fd, 32) {
                Ok(v) => v,
                Err(Errno { code }) => {
                    rt::os::close_quiet(sub_fd);
                    rt::DirFd::close_quiet(sub);
                    break 'defer_1 Err(Errno { code }.into());
                }
            };
            let sub_fd_close_err: i32 = match 'try_2: {
                match rt::os::close(sub_fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            match rt::DirFd::close(sub) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(sub_fd_close_err, 0);
            assert!(sub_cloexec);
            assert!(sub_fd_cloexec);
            assert_eq!(sub_n, 14);
            assert_eq!(
                &*(match bytes_to_str(&sub_buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "nested payload"
            );
            Ok(())
        };
        rt::os_tests::remove_all_quiet(&tmp);
        end_1__
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn dirfd_sync_flushes_an_opened_scratch_directory_closes_it_and_rejects_an_invalid_descriptor() {
    rt::testing::check(|| {
        let tmp: Str = rt::os::temp_dir("/tmp", "b2_dirfd_sync")?;
        let end_1__ = 'defer_1: {
            let dir: DirFd = match rt::DirFd::open_dir(&tmp) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let sync_code: i32 = match 'try_2: {
                match rt::DirFd::sync(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            let close_code: i32 = match 'try_3: {
                match rt::DirFd::close(dir) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(sync_code, 0);
            assert_eq!(close_code, 0);
            let bad: DirFd = rt::DirFd::from_raw(-1);
            let bad_code: i32 = match 'try_4: {
                match rt::DirFd::sync(&bad) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            rt::DirFd::close_quiet(bad);
            assert_eq!(bad_code, libc::EBADF);
            Ok(())
        };
        rt::os_tests::remove_all_quiet(&tmp);
        end_1__
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn dirfd_rejects_regular_files_with_enotdir_missing_entries_with_enoent_and_embedded_nul_with_einval()
 {
    rt::testing::check(|| {
        let tmp: Str = rt::os::temp_dir("/tmp", "b2_dirfd_err")?;
        let end_1__ = 'defer_1: {
            let file: Str = rt::path::join(&tmp, "plain.txt");
            match rt::os_tests::write_file(&file, "x") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let file_err: i32 = match 'try_2: {
                let bad: DirFd = match rt::DirFd::open_dir(&file) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                rt::DirFd::close_quiet(bad);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(file_err, libc::ENOTDIR);
            let nul_root: i32 = match 'try_3: {
                let bad: DirFd = match rt::DirFd::open_dir(&rt::path::join(&tmp, "bad\0dir")) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                rt::DirFd::close_quiet(bad);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(nul_root, libc::EINVAL);
            let root: DirFd = match rt::DirFd::open_dir(&tmp) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut root_scope = Scoped::new(root, rt::DirFd::close_quiet);
            let root = &mut *root_scope;
            let notdir_at: i32 = match 'try_4: {
                let bad: DirFd = match root.open_dir_at("plain.txt") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                rt::DirFd::close_quiet(bad);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(notdir_at, libc::ENOTDIR);
            let missing_dir: i32 = match 'try_5: {
                let bad: DirFd = match root.open_dir_at("nope") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                rt::DirFd::close_quiet(bad);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(missing_dir, libc::ENOENT);
            let missing_file: i32 = match 'try_6: {
                let bad: Fd = match root.open_file_at("nope.txt") {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                rt::os::close_quiet(bad);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(missing_file, libc::ENOENT);
            for &bad_rel in ["\0", "a\0b", "plain.txt\0"].iter() {
                let d_err: i32 = match 'try_8: {
                    let d: DirFd = match root.open_dir_at(bad_rel) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    rt::DirFd::close_quiet(d);
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(d_err, libc::EINVAL);
                let f_err: i32 = match 'try_9: {
                    let f: Fd = match root.open_file_at(bad_rel) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    rt::os::close_quiet(f);
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(f_err, libc::EINVAL);
                let s_err: i32 = match 'try_10: {
                    let _st = match root.fstatat(bad_rel, rt::os::AT_SYMLINK_NOFOLLOW) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(s_err, libc::EINVAL);
                let u_err: i32 = match 'try_11: {
                    match root.unlink_at(bad_rel, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(u_err, libc::EINVAL);
            }
            Ok(())
        };
        rt::os_tests::remove_all_quiet(&tmp);
        end_1__
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn remove_all_deletes_nested_dirs_regular_files_read_only_files_empty_subdirs_without_leaking_fds()
{
    rt::testing::check(|| {
        let wfd_before: u64 = { 0 };
        let lowest_before: i32 = {
            let probe_before: Fd = rt::os::open("/dev/null", rt::os::O_RDONLY, 0)?;
            let raw: i32 = probe_before.raw;
            rt::os::close(probe_before)?;
            raw
        };
        let root: Str = rt::os::temp_dir("/tmp", "b2_rm_tree")?;
        let end_1__ = 'defer_1: {
            match rt::os::mkdir_all(&rt::path::join(&root, "empty")) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::mkdir_all(&rt::path::join(&root, "a/b/c")) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::mkdir_all(&rt::path::join(&root, "a/empty_mid")) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os_tests::write_file(&rt::path::join(&root, "top.txt"), "top") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os_tests::write_file(&rt::path::join(&root, "a/b/c/deep.txt"), "deep") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let ro_path: Str = rt::path::join(&root, "ro.txt");
            match rt::os_tests::write_file(&ro_path, "readonly") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let ro_fd: Fd = match rt::os::open(&ro_path, rt::os::O_RDONLY, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let ro_err: i32 = match 'try_2: {
                match rt::os::fchmod(ro_fd.raw, 292) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            match rt::os::close(ro_fd) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(ro_err, 0);
            assert_eq!(
                (rt::sys::stat_mode(match rt::os::lstat(&ro_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }) & 146),
                0
            );
            // 24 levels deep to exercise recursive DirFd opening and closing.
            // 24 levels deep to exercise recursive DirFd opening and closing.
            let mut chain: Str = rt::path::join(&root, "deep");
            for i in 0u64..24 {
                chain = rt::path::join(&chain, &rt::text(&[&"d", &i]));
            }
            match rt::os::mkdir_all(&chain) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os_tests::write_file(&rt::path::join(&chain, "leaf.txt"), "leaf") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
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
            {
                let probe_after: Fd = match rt::os::open("/dev/null", rt::os::O_RDONLY, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let raw: i32 = probe_after.raw;
                match rt::os::close(probe_after) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(raw, lowest_before);
                Ok(())
            }
        };
        rt::os_tests::remove_all_quiet(&root);
        end_1__
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn windows_dirfd_and_remove_all_leak_zero_win_fd_table_slots_and_os_handles_across_64_iterations() {
    rt::testing::check(|| Ok(()));
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn remove_all_unlinks_internal_symlink_to_external_directory_leaving_target_and_sentinel_intact() {
    rt::testing::check(|| {
        let external: Str = rt::os::temp_dir("/tmp", "b2_rm_ext")?;
        let end_1__ = 'defer_1: {
            let sentinel: Str = rt::path::join(&external, "sentinel.txt");
            match rt::os_tests::write_file(&sentinel, "keep me intact") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let victim: Str = match rt::os::temp_dir("/tmp", "b2_rm_victim") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                let sub: Str = rt::path::join(&victim, "sub");
                match rt::os::mkdir_all(&sub) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                match rt::os_tests::write_file(&rt::path::join(&victim, "gone.txt"), "bye") {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                match rt::os_tests::make_symlink(&external, &rt::path::join(&victim, "link_top")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                match rt::os_tests::make_symlink(&external, &rt::path::join(&sub, "link_nested")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                match rt::os_tests::make_symlink(
                    "/tmp/b2_nonexistent_dangling_target_999",
                    &rt::path::join(&victim, "dangling"),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                match rt::os::remove_all(&victim) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert!(
                    !(match rt::os::exists(&victim) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    })
                );
                assert!(
                    (match rt::os::exists(&external) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    })
                );
                assert!(
                    (match rt::os::exists(&sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    })
                );
                assert_eq!(
                    &*(match rt::os_tests::read_file_str(&sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    }),
                    "keep me intact"
                );
                Ok(())
            };
            rt::os_tests::remove_all_quiet(&victim);
            end_2__
        };
        rt::os_tests::remove_all_quiet(&external);
        end_1__
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn remove_all_on_root_symlink_to_directory_removes_only_the_symlink_and_preserves_target() {
    rt::testing::check(|| {
        let external: Str = rt::os::temp_dir("/tmp", "b2_rm_root_ext")?;
        let end_1__ = 'defer_1: {
            let sentinel: Str = rt::path::join(&external, "sentinel.txt");
            match rt::os_tests::write_file(&sentinel, "still here") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let holder: Str = match rt::os::temp_dir("/tmp", "b2_rm_root_hold") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                let root_link: Str = rt::path::join(&holder, "dir_link");
                let dead_link: Str = rt::path::join(&holder, "dead_link");
                match rt::os_tests::make_symlink(&external, &root_link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                match rt::os_tests::make_symlink("/tmp/b2_nonexistent_root_target_999", &dead_link)
                {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                match rt::os::remove_all(&root_link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert!(
                    !(match rt::os::exists(&root_link) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    })
                );
                assert!(
                    (match rt::os::exists(&external) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    })
                );
                assert!(
                    (match rt::os::exists(&sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    })
                );
                assert_eq!(
                    &*(match rt::os_tests::read_file_str(&sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    }),
                    "still here"
                );
                match rt::os::remove_all(&dead_link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert!(
                    !(match rt::os::exists(&dead_link) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    })
                );
                Ok(())
            };
            rt::os_tests::remove_all_quiet(&holder);
            end_2__
        };
        rt::os_tests::remove_all_quiet(&external);
        end_1__
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn remove_all_handles_single_regular_file_enoent_embedded_nul_and_non_dir_parent() {
    rt::testing::check(|| {
        let tmp: Str = rt::os::temp_dir("/tmp", "b2_rm_single")?;
        let end_1__ = 'defer_1: {
            let file: Str = rt::path::join(&tmp, "one.txt");
            match rt::os_tests::write_file(&file, "solo") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let notdir_err: i32 = match 'try_2: {
                match rt::os::remove_all(&rt::path::join(&file, "child")) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            // Win32 CreateFileW reports ERROR_PATH_NOT_FOUND (ENOENT -> no-op) for a child beneath a regular file.
            // Win32 CreateFileW reports ERROR_PATH_NOT_FOUND (ENOENT -> no-op) for a child beneath a regular file.
            assert_eq!(notdir_err, ({ libc::ENOTDIR }));
            let dot_err = match 'try_3: {
                match rt::os::remove_all(&rt::text(&[&tmp, &"/."])) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(dot_err, libc::EINVAL);
            assert_eq!(
                &*(match rt::os_tests::read_file_str(&file) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "solo"
            );
            let slash_err = match 'try_4: {
                match rt::os::remove_all(&rt::text(&[&file, &"///"])) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(slash_err, libc::ENOTDIR);
            assert_eq!(
                &*(match rt::os_tests::read_file_str(&file) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "solo"
            );
            match rt::os::remove_all(&file) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                !(match rt::os::exists(&file) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert!(
                (match rt::os::exists(&tmp) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            // Missing path (already removed and never existed) succeeds quietly.
            // Missing path (already removed and never existed) succeeds quietly.
            match rt::os::remove_all(&file) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::remove_all(&rt::path::join(&tmp, "never_existed")) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let nul_err: i32 = match 'try_5: {
                match rt::os::remove_all(&rt::path::join(&tmp, "bad\0name")) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(nul_err, libc::EINVAL);
            Ok(())
        };
        rt::os_tests::remove_all_quiet(&tmp);
        end_1__
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn remaining_ms_rounds_up_returns_0_at_or_past_deadline_and_saturates_near_u64_max() {
    rt::testing::check(|| {
        assert_eq!(rt::os::remaining_ms(100, 100), 0);
        assert_eq!(rt::os::remaining_ms(50, 100), 0);
        assert_eq!(rt::os::remaining_ms(1, 0), 1);
        assert_eq!(rt::os::remaining_ms(999999, 0), 1);
        assert_eq!(rt::os::remaining_ms(1000000, 0), 1);
        assert_eq!(rt::os::remaining_ms(1000001, 0), 2);
        assert_eq!(rt::os::remaining_ms(2000000000000000, 0), 2000000000);
        assert_eq!(rt::os::remaining_ms(2000000000000001, 0), 2000000000);
        assert_eq!(rt::os::remaining_ms(u64::MAX, 0), 2000000000);
        assert_eq!(rt::os::remaining_ms(u64::MAX, 999998), 2000000000);
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn std_os_env_returns_notfound_on_non_utf_8_values_while_env_bytes_round_trips_exact_raw_bytes() {
    rt::testing::check(|| {
        {
            let pid: i32 = rt::raw::sys::os_raw_env_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = rt::raw::sys::os_raw_env_child::alarm(5);
                let _ = rt::raw::sys::os_raw_env_child::setenv_raw(
                    "NO_COLOR",
                    rt::os_tests::raw_env_buf(&[0xFF]),
                    1,
                );
                let _ = rt::raw::sys::os_raw_env_child::setenv_raw(
                    "HOME",
                    rt::os_tests::raw_env_buf(&[47, 116, 109, 112, 47, 0xFF]),
                    1,
                );
                let _ = rt::raw::sys::os_raw_env_child::setenv_raw(
                    "BLOOD_MIXED_RAW",
                    rt::os_tests::raw_env_buf(&[97, 0xFF, 98, 0xFE, 0x80, 99, 97, 102, 0xC3, 0xA9]),
                    1,
                );
                let _ = rt::raw::sys::os_raw_env_child::setenv_raw(
                    "BLOOD_EMPTY_RAW",
                    rt::os_tests::raw_env_buf(&[]),
                    1,
                );
                let _ = rt::raw::sys::os_raw_env_child::setenv_raw(
                    "BLOOD_VALID_RAW",
                    rt::os_tests::raw_env_buf(&[111, 107]),
                    1,
                );
                let _ = rt::raw::sys::os_raw_env_child::setenv_raw(
                    "BLOOD_CAFE_É",
                    rt::os_tests::raw_env_buf(&[99, 97, 102, 0xC3, 0xA9]),
                    1,
                );
                let _ = rt::raw::sys::os_raw_env_child::unsetenv("BLOOD_UNSET_RAW_991827");
                let ok: bool = {
                    let _layer_6 = rt::sys::SystemEnv::provide();

                    let no_color_missing: bool = match 'try_1: {
                        let _ = match rt::os::env("NO_COLOR") {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(NotFound {}) => true,
                    };
                    let home_missing: bool = match 'try_2: {
                        let _ = match rt::os::env("HOME") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(NotFound {}) => true,
                    };
                    let nul_missing: bool = match 'try_3: {
                        let _ = match rt::os::env("A\0B") {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(NotFound {}) => true,
                    };
                    let empty_name_missing: bool = match 'try_4: {
                        let _ = match rt::os::env("") {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(NotFound {}) => true,
                    };
                    let eq_name_missing: bool = match 'try_5: {
                        let _ = match rt::os::env("BLOOD_VALID_RAW=ok") {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(NotFound {}) => true,
                    };
                    let bad_bytes_none: bool = matches!(rt::os::env_bytes(""), None)
                        && matches!(rt::os::env_bytes("BLOOD_VALID_RAW=ok"), None)
                        && matches!(rt::os::env_bytes("A\0B"), None);
                    let sys_none: bool = matches!(rt::sys::env::var("NO_COLOR"), None)
                        && matches!(rt::sys::env::var("HOME"), None);
                    let valid_ok: bool = rt::os::env("BLOOD_VALID_RAW").unwrap_or_default() == "ok"
                        && rt::os::env("BLOOD_VALID_RAW").unwrap_or_default() == "ok"
                        && rt::os::env("BLOOD_EMPTY_RAW").unwrap_or_else(|_| Str::lit("x")) == ""
                        && rt::os::env("BLOOD_CAFE_É").unwrap_or_default() == "café"
                        && rt::os::env("BLOOD_CAFE_É").unwrap_or_default() == "café";
                    let nc_bytes_ok: bool = match rt::os::env_bytes("NO_COLOR") {
                        Some(value) => rt::os_tests::bytes_match(&value, &[0xFF]),
                        None => false,
                    };
                    let home_bytes_ok: bool = match rt::os::env_bytes("HOME") {
                        Some(value) => {
                            rt::os_tests::bytes_match(&value, &[47, 116, 109, 112, 47, 0xFF])
                        }
                        None => false,
                    };
                    let mixed_saved: Option<Bytes> = rt::os::env_bytes("BLOOD_MIXED_RAW");
                    // Mutate env afterward to prove env_bytes returned an owned copy.
                    // Mutate env afterward to prove env_bytes returned an owned copy.
                    let _ = rt::raw::sys::os_raw_env_child::setenv_raw(
                        "BLOOD_MIXED_RAW",
                        rt::os_tests::raw_env_buf(&[122]),
                        1,
                    );
                    let mixed_ok: bool = match mixed_saved {
                        Some(value) => rt::os_tests::bytes_match(
                            &value,
                            &[97, 0xFF, 98, 0xFE, 0x80, 99, 97, 102, 0xC3, 0xA9],
                        ),
                        None => false,
                    };
                    let empty_ok: bool = match rt::os::env_bytes("BLOOD_EMPTY_RAW") {
                        Some(value) => value.is_empty(),
                        None => false,
                    };
                    let unset_ok: bool =
                        matches!(rt::os::env_bytes("BLOOD_UNSET_RAW_991827"), None)
                            && matches!(rt::os::env_bytes("A\0B"), None)
                            && (match rt::os::env_bytes("BLOOD_CAFE_É") {
                                Some(value) => {
                                    rt::os_tests::bytes_match(&value, &[99, 97, 102, 0xC3, 0xA9])
                                }
                                None => false,
                            });
                    no_color_missing
                        && home_missing
                        && nul_missing
                        && empty_name_missing
                        && eq_name_missing
                        && bad_bytes_none
                        && sys_none
                        && valid_ok
                        && nc_bytes_ok
                        && home_bytes_ok
                        && mixed_ok
                        && empty_ok
                        && unset_ok
                };
                rt::raw::sys::proc_sys::_exit(if ok { 0 } else { 42 });
            }
            let status: i32 = rt::os_tests::wait_os_child(pid)?;
            let exited: bool = (status & 127) == 0;
            let code: i32 = (status >> 8i32) & 255;
            assert!(exited && code == 0);
            Ok(())
        }
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn std_os_env_and_std_os_env_bytes_read_through_std_sys_env_without_libc() {
    rt::testing::check(|| {
        let fixed: EnvMap = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[(Str::lit("OS_ENV_TEST_KEY"), Str::lit("hello"))],
        )?;
        {
            let _layer_2 = rt::sys::env::Fixed::provide(fixed.clone());

            assert_eq!(&*rt::os::env("OS_ENV_TEST_KEY")?, "hello");
            let missing: bool = match 'try_1: {
                let _ = match rt::os::env("OS_ENV_MISSING") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(NotFound {}) => true,
            };
            assert!(missing);
            let found: bool = match rt::os::env_bytes("OS_ENV_TEST_KEY") {
                Some(value) => rt::os_tests::bytes_match(&value, &[104, 101, 108, 108, 111]),
                None => false,
            };
            assert!(found);
            assert!(matches!(rt::os::env_bytes("OS_ENV_MISSING"), None));
            Ok(())
        }
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn std_os_target_os_std_os_macos_and_std_os_windows_agree_with_std_os_linux() {
    rt::testing::check(|| {
        let os: u8 = target_os() as u8;
        assert!(os <= 3);
        assert!(cfg!(target_os = "linux") == (os == 0));
        assert!(cfg!(target_os = "macos") == (os == 1));
        assert!(false == (os == 2));
        assert!(!(cfg!(target_os = "linux") && cfg!(target_os = "macos")));
        assert!(true);
        assert!(true);
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn win32_error_to_errno_maps_win32_and_winsock_codes_to_target_errno_constants() {
    rt::testing::check(|| {
        assert_eq!(rt::sys::win32_error_to_errno(1), libc::EINVAL);
        assert_eq!(rt::sys::win32_error_to_errno(2), libc::ENOENT);
        assert_eq!(rt::sys::win32_error_to_errno(3), libc::ENOENT);
        assert_eq!(rt::sys::win32_error_to_errno(203), libc::ENOENT);
        assert_eq!(rt::sys::win32_error_to_errno(4), libc::EMFILE);
        assert_eq!(rt::sys::win32_error_to_errno(5), libc::EACCES);
        assert_eq!(rt::sys::win32_error_to_errno(16), libc::EACCES);
        assert_eq!(rt::sys::win32_error_to_errno(32), libc::EACCES);
        assert_eq!(rt::sys::win32_error_to_errno(6), libc::EBADF);
        assert_eq!(rt::sys::win32_error_to_errno(8), libc::ENOMEM);
        assert_eq!(rt::sys::win32_error_to_errno(14), libc::ENOMEM);
        assert_eq!(rt::sys::win32_error_to_errno(17), libc::EXDEV);
        assert_eq!(rt::sys::win32_error_to_errno(50), libc::ENOTSUP);
        assert_eq!(rt::sys::win32_error_to_errno(80), libc::EEXIST);
        assert_eq!(rt::sys::win32_error_to_errno(183), libc::EEXIST);
        assert_eq!(rt::sys::win32_error_to_errno(87), libc::EINVAL);
        assert_eq!(rt::sys::win32_error_to_errno(109), libc::EPIPE);
        assert_eq!(rt::sys::win32_error_to_errno(232), libc::EPIPE);
        assert_eq!(rt::sys::win32_error_to_errno(233), libc::EPIPE);
        assert_eq!(rt::sys::win32_error_to_errno(111), libc::ENAMETOOLONG);
        assert_eq!(rt::sys::win32_error_to_errno(39), libc::ENOSPC);
        assert_eq!(rt::sys::win32_error_to_errno(112), libc::ENOSPC);
        assert_eq!(rt::sys::win32_error_to_errno(1295), libc::ENOSPC);
        assert_eq!(rt::sys::win32_error_to_errno(120), libc::ENOSYS);
        assert_eq!(rt::sys::win32_error_to_errno(145), libc::ENOTEMPTY);
        assert_eq!(rt::sys::win32_error_to_errno(170), libc::EBUSY);
        assert_eq!(rt::sys::win32_error_to_errno(206), libc::ENAMETOOLONG);
        assert_eq!(rt::sys::win32_error_to_errno(267), libc::ENOTDIR);
        assert_eq!(rt::sys::win32_error_to_errno(258), libc::ETIMEDOUT);
        assert_eq!(rt::sys::win32_error_to_errno(1460), libc::ETIMEDOUT);
        assert_eq!(rt::sys::win32_error_to_errno(1921), libc::ELOOP);
        assert_eq!(rt::sys::win32_error_to_errno(10004), libc::EINTR);
        assert_eq!(rt::sys::win32_error_to_errno(10013), libc::EACCES);
        assert_eq!(rt::sys::win32_error_to_errno(10022), libc::EINVAL);
        assert_eq!(rt::sys::win32_error_to_errno(10024), libc::EMFILE);
        assert_eq!(rt::sys::win32_error_to_errno(10048), libc::EADDRINUSE);
        assert_eq!(rt::sys::win32_error_to_errno(10053), libc::ECONNABORTED);
        assert_eq!(rt::sys::win32_error_to_errno(10054), libc::ECONNRESET);
        assert_eq!(rt::sys::win32_error_to_errno(10055), libc::ENOBUFS);
        assert_eq!(rt::sys::win32_error_to_errno(10061), libc::ECONNREFUSED);
        assert_eq!(rt::sys::win32_error_to_errno(999999), libc::EIO);
        assert_eq!(
            &*(Errno {
                code: libc::ECONNABORTED
            })
            .name(),
            "ECONNABORTED"
        );
        assert_eq!(&*(Errno { code: libc::ENFILE }).name(), "ENFILE");
        assert_eq!(
            &*(Errno {
                code: libc::ENOBUFS
            })
            .name(),
            "ENOBUFS"
        );
        assert_eq!(&*(Errno { code: libc::EPROTO }).name(), "EPROTO");
        assert!(
            rt::sys::io_of(rt::sys::win32_error_to_errno(109), "<stdout>").kind
                == IoKind::BrokenPipe
        );
        assert!(
            rt::sys::io_of(rt::sys::win32_error_to_errno(232), "<stdout>").kind
                == IoKind::BrokenPipe
        );
        assert!(rt::sys::io_of(rt::sys::win32_error_to_errno(2), "a").kind == IoKind::NotFound);
        assert!(rt::sys::io_of(rt::sys::win32_error_to_errno(5), "a").kind == IoKind::Denied);
        assert!(rt::sys::io_of(rt::sys::win32_error_to_errno(183), "a").kind == IoKind::Exists);
        assert!(rt::sys::io_of(rt::sys::win32_error_to_errno(145), "a").kind == IoKind::NotEmpty);
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn os_names_maps_each_os_and_target_constants_derive_from_its_target_row() {
    rt::testing::check(|| {
        let linux: OsNames = rt::os::os_names(Os::Linux);
        assert_eq!(&*linux.exe_suffix, "");
        assert_eq!(&*linux.test_bin_suffix, ".bin");
        assert_eq!(&*linux.dll_prefix, "lib");
        assert_eq!(&*linux.dll_suffix, ".so");
        assert_eq!(&*linux.null_device, "/dev/null");
        let macos: OsNames = rt::os::os_names(Os::MacOs);
        assert_eq!(&*macos.exe_suffix, "");
        assert_eq!(&*macos.test_bin_suffix, ".bin");
        assert_eq!(&*macos.dll_prefix, "lib");
        assert_eq!(&*macos.dll_suffix, ".dylib");
        assert_eq!(&*macos.null_device, "/dev/null");
        let windows: OsNames = rt::os::os_names(Os::Windows);
        assert_eq!(&*windows.exe_suffix, ".exe");
        assert_eq!(&*windows.test_bin_suffix, ".exe");
        assert_eq!(&*windows.dll_prefix, "");
        assert_eq!(&*windows.dll_suffix, ".dll");
        assert_eq!(&*windows.null_device, "NUL");
        let wasm: OsNames = rt::os::os_names(Os::Wasm);
        assert_eq!(&*wasm.exe_suffix, "");
        assert_eq!(&*wasm.test_bin_suffix, ".bin");
        assert_eq!(&*wasm.dll_prefix, "lib");
        assert_eq!(&*wasm.dll_suffix, ".so");
        assert_eq!(&*wasm.null_device, "/dev/null");
        let host: OsNames = rt::os::os_names(target_os());
        assert_eq!(&*rt::os::EXE_SUFFIX, &*host.exe_suffix);
        assert_eq!(&*rt::os::TEST_BIN_SUFFIX, &*host.test_bin_suffix);
        assert_eq!(&*rt::os::DLL_PREFIX, &*host.dll_prefix);
        assert_eq!(&*rt::os::DLL_SUFFIX, &*host.dll_suffix);
        assert_eq!(&*rt::os::NULL_DEVICE, &*host.null_device);
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn std_os_target_matches_std_os_target_os_derives_eq_ord_hash_show_pack_and_prunes_target_ops_via_match_is()
 {
    rt::testing::check(|| {
        let t: Os = target_os();
        let raw: u8 = target_os() as u8;
        assert!(t == rt::os_tests::OS_TEST_TARGET);
        assert!(rt::os_tests::OS_TEST_IS_WIN == (raw == 2));
        assert_eq!(rt::os_tests::os_prune_match_guard(false), raw);
        assert!(rt::os_tests::os_prune_is_and_eq_guard(false) == (raw == 2 || raw == 3));
        assert!((t == Os::Linux) == (raw == 0));
        assert!((t == Os::MacOs) == (raw == 1));
        assert!((t == Os::Windows) == (raw == 2));
        assert!((t == Os::Wasm) == (raw == 3));
        assert!(matches!(t, Os::Linux) == cfg!(target_os = "linux"));
        assert!(matches!(t, Os::MacOs) == cfg!(target_os = "macos"));
        assert!(matches!(t, Os::Windows) == false);
        assert!(Os::Linux < Os::MacOs && Os::MacOs < Os::Windows && Os::Windows < Os::Wasm);
        let mut shown: Str = Str::new();
        Piece::put(&Os::Windows, &mut shown);
        assert_eq!(&*shown, "Os.Windows");
        assert_eq!(
            rt::Hash::hash(&t),
            rt::Hash::hash(&rt::os_tests::OS_TEST_TARGET)
        );
        Ok(())
    });
}

// std/os_tests.blood
/// `std.os.args()` reads the process arguments through `std.sys.Env`, so a package that
/// declares `.Env` needs no `.Ffi` for them. This test is the compile-time proof of that wiring
/// (a regression to `std.os.Argv` would not typecheck here) plus the runtime check that every
/// `std.sys.Env.arg(i)` equals `args[i]` and the next arg is absent.
#[test]
#[cfg(test)]
fn std_os_args_reads_through_std_sys_env() {
    rt::testing::check(|| {
        let args: Vec<Str> = {
            let _layer_1 = rt::sys::SystemEnv::provide();

            rt::os::args()
        };
        for i in 0u64..args.len() as u64 {
            let arg: Option<Str> = {
                let _layer_3 = rt::sys::SystemEnv::provide();

                rt::sys::env::arg(i)
            };
            assert!(matches!(&arg, Some(value) if *value == args[i as usize]));
        }
        let count: u64 = args.len() as u64;
        let ended: bool = {
            let _layer_4 = rt::sys::SystemEnv::provide();

            matches!(rt::sys::env::arg(count), None)
        };
        assert!(ended);
        Ok(())
    });
}

// std/os_tests.blood
/// `std.os.Argv` reads the immutable process argument table, so a forked worker may call it
/// directly without hitting `WorkerViolation.UnsharedExtern`. Uses `PoolTasks` because
/// `std.os.Argv` reads native process memory and cannot execute in the VM fiber lane.
#[test]
#[cfg(test)]
fn std_os_argv_is_shareable_across_a_forked_worker() {
    rt::testing::check(|| {
        let missing: bool = rt::tasks::scope(|scope_1__| {
            let t: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> =
                scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(matches!(rt::raw::os::argv::get(1000000), None))
                });
            match t.join() {
                Ok(value) => value,
                Err(..) => false,
            }
        });
        assert!(missing);
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn raw_argv_honors_env_test_for_scalar_and_list_reads_without_decoding_or_skipping_empty_words() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::env::Test::provide();

        assert!(matches!(rt::os::arg_bytes(0), None));
        assert_eq!(rt::os::args_bytes().len() as u64, 0);
        rt::sys::env::Test::push_arg_bytes(b"\xff");
        rt::sys::env::Test::push_arg("");
        rt::sys::env::Test::push_arg("\u{fffd}");
        assert!(matches!(rt::os::arg_bytes(0), Some(raw) if rt::bytes::eq(&raw, b"\xff")));
        assert!(matches!(rt::os::arg_bytes(1), Some(empty) if empty.is_empty()));
        assert!(
            matches!(rt::os::arg_bytes(2), Some(literal) if rt::bytes::eq(&literal, b"\xef\xbf\xbd"))
        );
        assert!(matches!(rt::os::arg_bytes(3), None));
        let args = rt::os::args_bytes();
        assert_eq!(args.len() as u64, 3);
        assert!(rt::bytes::eq(&args[0], b"\xff"));
        assert_eq!(args[1].len() as u64, 0);
        assert!(rt::bytes::eq(&args[2], b"\xef\xbf\xbd"));
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn fs_lstat_reports_a_symbolic_link_itself_and_std_os_lstat_agrees_under_libc() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_os_lstat")?;
            let end_1__ = 'defer_1: {
                let target: Str = rt::path::join(&root, "target.txt");
                let link: Str = rt::path::join(&root, "link.txt");
                match rt::os_tests::write_file(&target, "payload") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os_tests::make_symlink(&target, &link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                // The service answers the link itself, so a caller with `needs { std.sys.Fs }` tells a
                // link from its target without reaching for std.os.Libc or any FFI symbol.
                // The service answers the link itself, so a caller with `needs { std.sys.Fs }` tells a
                // link from its target without reaching for std.os.Libc or any FFI symbol.
                let linked: Stat = match rt::sys::fs::lstat(&link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(matches!(linked.kind, FileKind::Symlink));
                let plain: Stat = match rt::sys::fs::stat(&link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(matches!(plain.kind, FileKind::Symlink));
                assert_eq!(linked.len, plain.len);
                let real: Stat = match rt::sys::fs::lstat(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(matches!(real.kind, FileKind::File));
                assert_eq!(real.len, 7);
                // The libc-facing call answers the same, for code that already holds Libc.
                // The libc-facing call answers the same, for code that already holds Libc.
                let raw: CStat = match rt::os::lstat(&link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!((rt::sys::stat_mode(raw) & 61440), 40960);
                Ok(())
            };
            let _ = match 'try_2: {
                match rt::os::remove_all(&root.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { .. }) => 0,
            };
            end_1__
        }
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn os_from_tag_and_dns_eai_for_os_cover_all_std_os_os_variants_and_tag_fallback() {
    rt::testing::check(|| {
        assert!(rt::os_from_tag(0) == Os::Linux);
        assert!(rt::os_from_tag(1) == Os::MacOs);
        assert!(rt::os_from_tag(2) == Os::Windows);
        assert!(rt::os_from_tag(3) == Os::Wasm);
        assert!(rt::os_from_tag(255) == Os::Wasm);
        assert!(rt::os_from_tag(target_os() as u8) == target_os());
        assert_eq!(rt::dns_eai_for_os(Os::Linux).noname, -2);
        assert_eq!(rt::dns_eai_for_os(Os::MacOs).noname, 8);
        assert_eq!(rt::dns_eai_for_os(Os::Windows).noname, 11001);
        assert_eq!(rt::dns_eai_for_os(Os::Wasm).noname, 8);
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn sockvalue_le_accessors_round_trip_exact_max_offsets_without_touching_neighbor_bytes() {
    rt::testing::check(|| {
        let mut v: SockValue = SockValue { bytes: [0xAA; 128] };
        rt::SockValue::put_u32_le(&mut v, 124, 0x1234_5678);
        assert_eq!(rt::SockValue::load_u32_le(v, 124), 0x1234_5678);
        assert_eq!(v.bytes[123], 0xAA);
        let mut w: SockValue = SockValue { bytes: [0x55; 128] };
        rt::SockValue::put_u64_le(&mut w, 120, 0x0123_4567_89ab_cdef);
        assert_eq!(rt::SockValue::load_u64_le(w, 120), 0x0123_4567_89ab_cdef);
        assert_eq!(w.bytes[119], 0x55);
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn rename_noreplace_unsupported_matches_only_flag_unsupported_codes_and_win_can_clear_readonly_requires_nlink_1()
 {
    rt::testing::check(|| {
        assert!(rt::rename_noreplace_unsupported(libc::ENOSYS));
        assert!(rt::rename_noreplace_unsupported(libc::ENOTSUP));
        assert!(rt::rename_noreplace_unsupported(libc::EINVAL));
        assert!(rt::rename_noreplace_unsupported(rt::rt::TH_EOPNOTSUPP) == true);
        assert!(!rt::rename_noreplace_unsupported(libc::EXDEV));
        assert!(!rt::rename_noreplace_unsupported(libc::EPERM));
        assert!(!rt::rename_noreplace_unsupported(libc::EEXIST));
        assert!(!rt::rename_noreplace_unsupported(libc::ENOENT));
        assert!(!rt::rename_noreplace_unsupported(libc::ENOSPC));
        assert!(!rt::rename_noreplace_unsupported(libc::EIO));
        assert!(rt::win_can_clear_readonly(
            rt::WIN_ATTR_READONLY,
            1,
            ReadonlyStripScope::NonDirectoryOnly
        ));
        assert!(!rt::win_can_clear_readonly(
            rt::WIN_ATTR_READONLY,
            0,
            ReadonlyStripScope::NonDirectoryOnly
        ));
        assert!(!rt::win_can_clear_readonly(
            rt::WIN_ATTR_READONLY,
            2,
            ReadonlyStripScope::NonDirectoryOnly
        ));
        assert!(!rt::win_can_clear_readonly(
            rt::WIN_ATTR_NORMAL,
            1,
            ReadonlyStripScope::NonDirectoryOnly
        ));
        assert!(!rt::win_can_clear_readonly(
            rt::WIN_ATTR_READONLY | rt::WIN_ATTR_DIRECTORY,
            1,
            ReadonlyStripScope::NonDirectoryOnly
        ));
        assert!(rt::win_can_clear_readonly(
            rt::WIN_ATTR_READONLY | rt::WIN_ATTR_REPARSE_POINT,
            1,
            ReadonlyStripScope::NonDirectoryOnly
        ));
        assert!(rt::win_can_clear_readonly(
            rt::WIN_ATTR_READONLY | rt::WIN_ATTR_DIRECTORY,
            1,
            ReadonlyStripScope::AllowDirectory
        ));
        assert!(!rt::win_can_clear_readonly(
            rt::WIN_ATTR_READONLY | rt::WIN_ATTR_DIRECTORY,
            0,
            ReadonlyStripScope::AllowDirectory
        ));
        assert!(!rt::win_can_clear_readonly(
            rt::WIN_ATTR_READONLY | rt::WIN_ATTR_DIRECTORY,
            2,
            ReadonlyStripScope::AllowDirectory
        ));
        Ok(())
    });
}

// std/os_tests.blood
#[test]
#[cfg(test)]
fn publish_rename_noreplace_moves_onto_absent_targets_refuses_existing_targets_with_eexist_and_validates_empty_nul_and_wind()
 {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::SystemFs::provide();
            let _layer_6 = rt::sys::SystemEnv::provide();

            let empty_code: i32 = match 'try_1: {
                let _ = match rt::publish_rename_noreplace("", "b") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(empty_code, libc::ENOENT);
            let nul_code: i32 = match 'try_2: {
                let _ = match rt::publish_rename_noreplace("a\0b", "c") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(nul_code, libc::EINVAL);
            let dir = rt::os::temp_dir(&rt::sys::temp_dir(), "os-noreplace")?;
            let end_3__ = 'defer_3: {
                let a = rt::text(&[&dir, &"/a"]);
                let b = rt::text(&[&dir, &"/b"]);
                let c = rt::text(&[&dir, &"/c"]);
                match rt::sys::fs::write_atomic(&a, &"alpha".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_3 Err(e.into()),
                };
                let outcome = match rt::publish_rename_noreplace(&a, &c) {
                    Ok(v) => v,
                    Err(e) => break 'defer_3 Err(e.into()),
                };
                if matches!(outcome, RenameNoReplaceOutcome::Unsupported) {
                    break 'defer_3 Ok(());
                }
                assert!(
                    !(match rt::sys::fs::exists(&a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    })
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&c) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    }),
                    "alpha"
                );
                match rt::sys::fs::write_atomic(&b, &"beta".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_3 Err(e.into()),
                };
                let existed: i32 = match 'try_4: {
                    let _ = match rt::publish_rename_noreplace(&b, &c) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(existed, libc::EEXIST);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    }),
                    "beta"
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&c) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    }),
                    "alpha"
                );
                // Non-verbatim trailing dot/space fails `EINVAL` directly (never `.Unsupported`).
                // Verbatim `\\?\` destination works for absent and fails `EEXIST` on existing.
                Ok(())
            };
            rt::os::remove_all(&dir).unwrap_or_else(|_| ());
            end_3__
        }
    });
}
