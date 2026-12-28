//! Translated from `std.tests.fs_ops`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn ensure_parent_creates_nested_parent_directories_and_ignores_bare_names() {
    rt::testing::check(|| {
        rt::fs_ops::ensure_parent("bare-file.txt")?;
        rt::fs_ops::ensure_parent("./bare-file.txt")?;
        rt::fs_ops::ensure_parent("/top-level.txt")?;
        rt::fs_ops::ensure_parent("/")?;
        rt::fs_ops::ensure_parent("///")?;
        rt::fs_ops::ensure_parent("")?;
        let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_parent")?;
        let target: Str = rt::path::join(&root, "a/b/c/out.txt");
        let parent: Str = rt::path::join(&root, "a/b/c");
        assert!(!rt::os::exists(&parent)?);
        rt::fs_ops::ensure_parent(&target)?;
        assert!(rt::os::exists(&parent)?);
        rt::fs_ops::ensure_parent(&target)?;
        assert!(rt::os::exists(&parent)?);
        rt::os::remove_all(&root)?;
        Ok(())
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn write_atomic_writes_and_replaces_files_cleanly_and_fs_read_text_reports_misses_and_bad_utf8() {
    rt::testing::check(|| {
        let _layer_4 = rt::sys::SystemFs::provide();

        let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_rw")?;
        let file: Str = rt::path::join(&root, "nested/config.txt");
        assert!(
            (match 'try_1: {
                let _ = match rt::sys::fs::read_text(&file) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(IoError { .. })) => true,
                Err(rt::OneOf2::B(Malformed { .. })) => false,
            })
        );
        rt::fs_ops::ensure_parent(&file)?;
        let v1: Vec<u8> = "hello world".as_bytes().to_vec();
        rt::fs_ops::write_atomic(&file, &v1)?;
        assert_eq!(&*rt::sys::fs::read_text(&file)?, "hello world");
        let v2: Vec<u8> = "updated text".as_bytes().to_vec();
        rt::fs_ops::write_atomic(&file, &v2)?;
        assert_eq!(&*rt::sys::fs::read_text(&file)?, "updated text");
        let bad_file: Str = rt::path::join(&root, "nested/bad.bin");
        let bad: Vec<u8> = vec![255, 254, 253];
        rt::fs_ops::write_atomic(&bad_file, &bad)?;
        assert!(
            (match 'try_2: {
                let _ = match rt::sys::fs::read_text(&bad_file) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::B(Malformed { .. })) => true,
                Err(rt::OneOf2::A(IoError { .. })) => false,
            })
        );
        let empty_file: Str = rt::path::join(&root, "nested/empty.txt");
        let empty: Vec<u8> = Vec::new();
        rt::fs_ops::write_atomic(&empty_file, &empty)?;
        assert_eq!(&*rt::sys::fs::read_text(&empty_file)?, "");
        let missing_parent: Str = rt::path::join(&root, "no-such-dir/file.txt");
        let err_code: i32 = match 'try_3: {
            match rt::fs_ops::write_atomic(&missing_parent, &v1) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
        assert_eq!(err_code, libc::ENOENT);
        rt::os::remove_all(&root)?;
        Ok(())
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn walk_dir_lists_a_tree_depth_first_in_name_order_with_depth_and_kind() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();

        let flavor: PathFlavor = rt::path::host_flavor();
        let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_walk")?;
        let a: Str = rt::path::join_in(flavor, &root, "a");
        let ab: Str = rt::path::join_in(flavor, &a, "b");
        let c: Str = rt::path::join_in(flavor, &root, "c");
        let xf: Str = rt::path::join_in(flavor, &root, "x.txt");
        let yf: Str = rt::path::join_in(flavor, &a, "y.txt");
        let zf: Str = rt::path::join_in(flavor, &ab, "z.txt");
        rt::os::mkdir_all(&ab)?;
        rt::os::mkdir_all(&c)?;
        {
            let x: Vec<u8> = "x".as_bytes().to_vec();
            rt::fs_ops::write_atomic(&xf, &x)?;
            let y: Vec<u8> = "y".as_bytes().to_vec();
            rt::fs_ops::write_atomic(&yf, &y)?;
            let z: Vec<u8> = "z".as_bytes().to_vec();
            rt::fs_ops::write_atomic(&zf, &z)?;
        }
        let got: Vec<WalkEntry> = rt::fs_ops::walk_dir(&root)?;
        assert_eq!(got.len() as u64, 6);
        assert_eq!(&*got.get(0).cloned().ok_or(NotFound {})?.path, &*a);
        assert!(got.get(0).cloned().ok_or(NotFound {})?.is_dir);
        assert_eq!(got.get(0).cloned().ok_or(NotFound {})?.depth, 1);
        assert_eq!(&*got.get(1).cloned().ok_or(NotFound {})?.path, &*ab);
        assert!(got.get(1).cloned().ok_or(NotFound {})?.is_dir);
        assert_eq!(got.get(1).cloned().ok_or(NotFound {})?.depth, 2);
        assert_eq!(&*got.get(2).cloned().ok_or(NotFound {})?.path, &*zf);
        assert!(!got.get(2).cloned().ok_or(NotFound {})?.is_dir);
        assert_eq!(got.get(2).cloned().ok_or(NotFound {})?.depth, 3);
        assert_eq!(&*got.get(3).cloned().ok_or(NotFound {})?.path, &*yf);
        assert!(!got.get(3).cloned().ok_or(NotFound {})?.is_dir);
        assert_eq!(got.get(3).cloned().ok_or(NotFound {})?.depth, 2);
        assert_eq!(&*got.get(4).cloned().ok_or(NotFound {})?.path, &*c);
        assert!(got.get(4).cloned().ok_or(NotFound {})?.is_dir);
        assert_eq!(got.get(4).cloned().ok_or(NotFound {})?.depth, 1);
        assert_eq!(&*got.get(5).cloned().ok_or(NotFound {})?.path, &*xf);
        assert!(!got.get(5).cloned().ok_or(NotFound {})?.is_dir);
        assert_eq!(got.get(5).cloned().ok_or(NotFound {})?.depth, 1);
        let again: Vec<WalkEntry> = rt::fs_ops::walk_dir(&root)?;
        assert_eq!(again.len() as u64, got.len() as u64);
        assert_eq!(
            &*again.get(2).cloned().ok_or(NotFound {})?.path,
            &*got.get(2).cloned().ok_or(NotFound {})?.path
        );
        rt::os::remove_all(&root)?;
        Ok(())
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn walk_dir_answers_empty_for_an_empty_directory_and_fails_on_a_missing_root() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_walk_empty")?;
        let got: Vec<WalkEntry> = rt::fs_ops::walk_dir(&root)?;
        assert_eq!(got.len() as u64, 0);
        rt::os::remove_all(&root)?;
        let missing: bool = match 'try_1: {
            Ok((match rt::fs_ops::walk_dir(&root) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            })
            .is_empty())
        } {
            Ok(v) => v,
            Err(IoError { .. }) => true,
        };
        assert!(missing);
        Ok(())
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn tempfile_keeps_a_unique_file_on_close_appends_across_writes_and_removes_cleanly() {
    rt::testing::check(|| {
        let _layer_4 = rt::sys::SystemFs::provide();
        let _layer_5 = rt::sys::SystemEnv::provide();

        let one: TempFile = rt::TempFile::create("b2_fs_ops_tf")?;
        let p1: Str = one.path();
        let ex1: Result<bool, IoError> = match 'try_1: {
            let ok = match rt::sys::fs::exists(&p1) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let hello: Vec<u8> = "hello ".as_bytes().to_vec();
            match one.write_all(&hello) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let world: Vec<u8> = "world".as_bytes().to_vec();
            match one.write_all(&world) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Ok(ok))
        } {
            Ok(v) => v,
            Err(e) => Err(e.clone()),
        };
        let ok1: bool = match ex1 {
            Err(e) => {
                rt::TempFile::remove(one);
                return Err(e.into());
            }
            Ok(ok) => ok,
        };
        rt::TempFile::close(one)?;
        let end_2__ = 'defer_2: {
            assert!(ok1);
            {
                assert_eq!(
                    match rt::fs_ops_tests::file_perm(&p1) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    384
                );
            }
            assert_eq!(
                &*(match rt::sys::fs::read_text(&p1) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                }),
                "hello world"
            );
            match rt::sys::fs::remove(&p1) {
                Ok(v) => v,
                Err(e) => break 'defer_2 Err(e.into()),
            };
            assert!(
                !(match rt::sys::fs::exists(&p1) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                })
            );
            let p2: Str = {
                let two: TempFile = match rt::TempFile::create("b2_fs_ops_tf") {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let mut two_scope = Scoped::new(two, rt::TempFile::remove);
                let two = &mut *two_scope;
                let p: Str = two.path();
                assert!(p != p1);
                assert!(
                    (match rt::sys::fs::exists(&p) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    })
                );
                p
            };
            assert!(
                !(match rt::sys::fs::exists(&p2) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                })
            );
            let p3: Str = {
                let three: TempFile = match rt::TempFile::create("b2_fs_ops_tf") {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let mut three_scope = Scoped::new(three, rt::TempFile::remove);
                let three = &mut *three_scope;
                let p: Str = three.path();
                assert!(p != p2);
                let nothing: Vec<u8> = Vec::new();
                match three.write_all(&nothing) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                p
            };
            assert!(
                !(match rt::sys::fs::exists(&p3) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                })
            );
            Ok(())
        };
        let _ = match 'try_3: {
            match rt::sys::fs::remove(&p1) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        end_2__
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn replace_file_creates_new_files_0600_and_preserves_existing_regular_file_modes() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();

        let root: Str = rt::os::temp_dir("/tmp", "b2_fs_replace_mode")?;
        let fresh: Str = rt::path::join(&root, "fresh.bin");
        let secret: Str = rt::path::join(&root, "secret.key");
        let shared: Str = rt::path::join(&root, "shared.txt");
        let exec_f: Str = rt::path::join(&root, "tool.sh");
        let ro_f: Str = rt::path::join(&root, "readonly.txt");
        let body: Vec<u8> = "payload".as_bytes().to_vec();
        let next: Vec<u8> = "updated".as_bytes().to_vec();
        rt::os::save_atomic(&fresh, &body)?;
        assert_eq!(rt::fs_ops_tests::file_perm(&fresh)?, 384);
        rt::fs_ops_tests::make_file_with_mode(&secret, 384)?;
        rt::os::save_atomic(&secret, &next)?;
        assert_eq!(rt::fs_ops_tests::file_perm(&secret)?, 384);
        rt::fs_ops_tests::make_file_with_mode(&shared, 420)?;
        rt::os::save_atomic(&shared, &next)?;
        assert_eq!(rt::fs_ops_tests::file_perm(&shared)?, 420);
        rt::fs_ops_tests::make_file_with_mode(&exec_f, 493)?;
        rt::os::save_atomic(&exec_f, &next)?;
        assert_eq!(rt::fs_ops_tests::file_perm(&exec_f)?, 493);
        rt::fs_ops_tests::make_file_with_mode(&ro_f, 256)?;
        rt::os::save_atomic(&ro_f, &next)?;
        assert_eq!(rt::fs_ops_tests::file_perm(&ro_f)?, 256);
        assert_eq!(&*rt::sys::fs::read_text(&ro_f)?, "updated");
        rt::os::remove_all(&root)?;
        Ok(())
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn o_directory_selects_linux_arm64_16384_x86_64_65536_darwin_1048576_and_checks_real_paths() {
    rt::testing::check(|| {
        assert_eq!(rt::os::o_directory_for(true, CpuArch::Aarch64), 16384);
        assert_eq!(rt::os::o_directory_for(true, CpuArch::X86_64), 65536);
        assert_eq!(rt::os::o_directory_for(false, CpuArch::Aarch64), 1048576);
        assert_eq!(rt::os::o_directory_for(false, CpuArch::X86_64), 1048576);
        assert_eq!(
            rt::os::o_directory(),
            rt::os::o_directory_for(cfg!(target_os = "linux"), rt::os::host_cpu())
        );
        {
            let root: Str = rt::os::temp_dir("/tmp", "b2_fs_odir")?;
            let file: Str = rt::path::join(&root, "plain.txt");
            let body: Vec<u8> = "x".as_bytes().to_vec();
            rt::os::save_atomic(&file, &body)?;
            let dfd: Fd = rt::os::open(&root, rt::os::O_RDONLY | rt::os::o_directory(), 0)?;
            rt::os::close_quiet(dfd);
            let err: i32 = match 'try_1: {
                let ffd: Fd = match rt::os::open(&file, rt::os::O_RDONLY | rt::os::o_directory(), 0)
                {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                rt::os::close_quiet(ffd);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(err, libc::ENOTDIR);
            rt::os::remove_all(&root)?;
            Ok(())
        }
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn tempfile_rejects_invalid_prefixes_falls_back_on_empty_tmpdir_and_works_over_std_sys_fs() {
    rt::testing::check(|| {
        let empty_env: EnvMap = rt::EnvMap::from(&[(Str::lit("TMPDIR"), Str::new())])?;
        {
            let _layer_3 = rt::sys::MemFs::provide();
            let _layer_4 = rt::sys::env::Fixed::provide(empty_env.clone());

            let flavor: PathFlavor = rt::path::host_flavor();
            let base: Str = rt::sys::temp_dir_for(flavor);
            {
                assert_eq!(&*base, "/tmp");
            }
            rt::sys::fs::make_dir_all(&base)?;
            for &bad in ["a/b", "../x", "a\\b", ".", "..", "x\0y"].iter() {
                let invalid: bool = match 'try_2: {
                    let t: TempFile = match rt::TempFile::create(bad) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    rt::TempFile::remove(t);
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                };
                assert!(invalid);
            }
            let ep: Str = {
                let empty_tf: TempFile = rt::TempFile::create("b2_tf_empty_tmp")?;
                let mut empty_tf_scope = Scoped::new(empty_tf, rt::TempFile::remove);
                let empty_tf = &mut *empty_tf_scope;
                let p: Str = empty_tf.path();
                let want: Str = rt::path::join_in(
                    flavor,
                    &base,
                    &rt::os::temp_name("", "b2_tf_empty_tmp", 0, 0),
                );
                assert_eq!(&*p, &*want);
                let payload: Vec<u8> = "empty-tmpdir".as_bytes().to_vec();
                empty_tf.write_all(&payload)?;
                assert_eq!(&*rt::sys::fs::read_text(&p)?, "empty-tmpdir");
                p
            };
            assert!(!rt::sys::fs::exists(&ep)?);
        }
        {
            let _layer_5 = rt::sys::SystemFs::provide();
            let _layer_6 = rt::sys::SystemEnv::provide();

            let tf: TempFile = rt::TempFile::create("b2_tf_hard")?;
            let p: Str = tf.path();
            rt::TempFile::close(tf)?;
            assert!(rt::sys::fs::exists(&p)?);
            rt::sys::fs::remove(&p)?;
            assert!(!rt::sys::fs::exists(&p)?);
            let p2: Str = {
                let tf2: TempFile = rt::TempFile::create("b2_tf_rm_only")?;
                let mut tf2_scope = Scoped::new(tf2, rt::TempFile::remove);
                let tf2 = &mut *tf2_scope;
                let p: Str = tf2.path();
                assert!(rt::sys::fs::exists(&p)?);
                p
            };
            assert!(!rt::sys::fs::exists(&p2)?);
            Ok(())
        }
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn tempfile_falls_back_with_no_tmpdir_and_round_trips_over_memfs() {
    rt::testing::check(|| {
        let empty_env: EnvMap = rt::EnvMap::empty();
        {
            let _layer_1 = rt::sys::MemFs::provide();
            let _layer_2 = rt::sys::env::Fixed::provide(empty_env.clone());

            let flavor: PathFlavor = rt::path::host_flavor();
            let base: Str = rt::sys::temp_dir_for(flavor);
            {
                assert_eq!(&*base, "/tmp");
            }
            rt::sys::fs::make_dir_all(&base)?;
            let p: Str = {
                let tf: TempFile = rt::TempFile::create("b2_tf_unset")?;
                let mut tf_scope = Scoped::new(tf, rt::TempFile::remove);
                let tf = &mut *tf_scope;
                let p: Str = tf.path();
                let want: Str =
                    rt::path::join_in(flavor, &base, &rt::os::temp_name("", "b2_tf_unset", 0, 0));
                assert_eq!(&*p, &*want);
                let payload: Vec<u8> = "memfs-roundtrip".as_bytes().to_vec();
                tf.write_all(&payload)?;
                assert_eq!(&*rt::sys::fs::read_text(&p)?, "memfs-roundtrip");
                p
            };
            assert!(!rt::sys::fs::exists(&p)?);
            Ok(())
        }
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn tempfile_retries_collisions_exhausts_64_names_and_propagates_missing_dir_errors_over_memfs() {
    rt::testing::check(|| {
        let vtmp_env: EnvMap = rt::EnvMap::from(&[
            (Str::lit("TMPDIR"), Str::lit("/vtmp")),
            (Str::lit("TEMP"), Str::lit("/vtmp")),
            (Str::lit("TMP"), Str::lit("/vtmp")),
        ])?;
        {
            let _layer_5 = rt::sys::MemFs::provide();
            let _layer_6 = rt::sys::env::Fixed::provide(vtmp_env.clone());

            rt::sys::fs::make_dir_all("/vtmp")?;
            let flavor: PathFlavor = rt::path::host_flavor();
            let retry_prefix: Str = Str::lit("b2_tf_retry");
            for n in 0u64..3 {
                let taken: Str =
                    rt::path::join_in(flavor, "/vtmp", &rt::os::temp_name("", &retry_prefix, 0, n));
                let mut tag: Str = Str::lit("taken-");
                rt::text::push_u64(&mut tag, n);
                rt::sys::fs::write(&taken, &tag.as_bytes().to_vec())?;
            }
            let p: Str = {
                let tf: TempFile = rt::TempFile::create(&retry_prefix)?;
                let mut tf_scope = Scoped::new(tf, rt::TempFile::remove);
                let tf = &mut *tf_scope;
                let p: Str = tf.path();
                let want: Str =
                    rt::path::join_in(flavor, "/vtmp", &rt::os::temp_name("", &retry_prefix, 0, 3));
                assert_eq!(&*p, &*want);
                let payload: Vec<u8> = "fresh".as_bytes().to_vec();
                tf.write_all(&payload)?;
                assert_eq!(&*rt::sys::fs::read_text(&p)?, "fresh");
                p
            };
            assert!(!rt::sys::fs::exists(&p)?);
            for n in 0u64..3 {
                let taken: Str =
                    rt::path::join_in(flavor, "/vtmp", &rt::os::temp_name("", &retry_prefix, 0, n));
                let mut tag: Str = Str::lit("taken-");
                rt::text::push_u64(&mut tag, n);
                assert_eq!(&*rt::sys::fs::read_text(&taken)?, &*tag);
            }
            let full_prefix: Str = Str::lit("b2_tf_full");
            for n in 0u64..64 {
                let taken: Str =
                    rt::path::join_in(flavor, "/vtmp", &rt::os::temp_name("", &full_prefix, 0, n));
                rt::sys::fs::write(&taken, &"full".as_bytes().to_vec())?;
            }
            let full_kind: IoKind = match 'try_4: {
                let t: TempFile = match rt::TempFile::create(&full_prefix) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                rt::TempFile::remove(t);
                Ok(IoKind::Invalid)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(full_kind == IoKind::Exists);
            let beyond: Str =
                rt::path::join_in(flavor, "/vtmp", &rt::os::temp_name("", &full_prefix, 0, 64));
            assert!(!rt::sys::fs::exists(&beyond)?);
        }
        let missing_env: EnvMap = rt::EnvMap::from(&[
            (Str::lit("TMPDIR"), Str::lit("/no_such_dir")),
            (Str::lit("TEMP"), Str::lit("/no_such_dir")),
            (Str::lit("TMP"), Str::lit("/no_such_dir")),
        ])?;
        {
            let _layer_8 = rt::sys::MemFs::provide();
            let _layer_9 = rt::sys::env::Fixed::provide(missing_env.clone());

            let missing_kind: IoKind = match 'try_7: {
                let t: TempFile = match rt::TempFile::create("b2_tf_missing") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                rt::TempFile::remove(t);
                Ok(IoKind::Invalid)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(missing_kind == IoKind::NotFound);
            Ok(())
        }
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn dirfd_open_dir_nofollow_open_dir_at_nofollow_fstatat_unlink_at_and_cstat_accessors() {
    rt::testing::check(|| {
        let _layer_6 = rt::sys::SystemFs::provide();

        let root: Str = rt::os::temp_dir("/tmp", "b2_dirfd_stat")?;
        let end_1__ = 'defer_1: {
            let sub_path: Str = rt::path::join(&root, "sub");
            match rt::os::mkdir_all(&sub_path) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let f_path: Str = rt::path::join(&root, "file.bin");
            let h_path: Str = rt::path::join(&root, "hard.bin");
            match rt::sys::fs::write(&f_path, &"hello-dirfd".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(rt::fs_ops_tests::run_sh_ok(
                "ln -s sub \"$1/symdir\" && ln -s file.bin \"$1/symfile\"",
                &root.clone()
            ));
            let sym_err: i32 = match 'try_2: {
                let d: DirFd = match rt::DirFd::open_dir_nofollow(&rt::path::join(&root, "symdir"))
                {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                rt::DirFd::close_quiet(d);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert!((sym_err == libc::ELOOP || sym_err == libc::ENOTDIR));
            let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
            let dir = &mut *dir_scope;
            let sub_sym_err: i32 = match 'try_3: {
                let d: DirFd = match dir.open_dir_at_nofollow("symdir") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                rt::DirFd::close_quiet(d);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert!((sub_sym_err == libc::ELOOP || sub_sym_err == libc::ENOTDIR));
            let sub: DirFd = match dir.open_dir_at_nofollow("sub") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::DirFd::close(sub) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let st_file: CStat =
                match dir.fstatat("file.bin", rt::os::AT_SYMLINK_NOFOLLOW | rt::os::AT_REALDEV) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
            assert_eq!(rt::sys::stat_size(st_file), 11);
            assert!(rt::sys::stat_dev(st_file) != 0);
            assert_eq!(rt::sys::stat_nlink(st_file), 1);
            assert!(rt::sys::stat_blocks(st_file) >= 0);
            let ct: Timespec = rt::sys::stat_ctime(st_file);
            assert!(ct.sec > 0 && ct.nsec >= 0 && ct.nsec < 1000000000);
            if cfg!(target_os = "linux") {
                assert_eq!(rt::sys::stat_flags(st_file), 0);
            }
            {
                let _ = match rt::raw::sys::fs_sys::link(&f_path, &h_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
            }
            let st_linked: CStat = match dir.fstatat("file.bin", rt::os::AT_SYMLINK_NOFOLLOW) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(rt::sys::stat_nlink(st_linked), 2);
            assert_eq!(rt::sys::stat_dev(st_linked), rt::sys::stat_dev(st_file));
            assert_eq!(rt::sys::stat_ino(st_linked), rt::sys::stat_ino(st_file));
            let st_sym: CStat = match dir.fstatat("symfile", rt::os::AT_SYMLINK_NOFOLLOW) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let st_follow: CStat = match dir.fstatat("symfile", 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!((rt::sys::stat_mode(st_sym) & 61440), 40960);
            assert!(
                (rt::sys::stat_mode(st_follow) & 61440) == 32768
                    && rt::sys::stat_size(st_follow) == 11
            );
            let nul_err: i32 = match 'try_4: {
                let _ = match dir.fstatat("bad\0name", 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(nul_err, libc::EINVAL);
            match dir.unlink_at("hard.bin", 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                rt::sys::stat_nlink(match dir.fstatat("file.bin", rt::os::AT_SYMLINK_NOFOLLOW) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                1
            );
            match dir.unlink_at("sub", rt::os::AT_REMOVEDIR) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                !(match rt::os::exists(&sub_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            Ok(())
        };
        let _ = match 'try_5: {
            match rt::os::remove_all(&root.clone()) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(0i32)
        } {
            Ok(v) => v,
            Err(Errno { .. }) => 0,
        };
        end_1__
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn dirfd_list_dir_and_list_dir_into_read_directly_from_open_descriptor_without_extra_open() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::SystemFs::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_dirfd_list")?;
            let end_1__ = 'defer_1: {
                match rt::sys::fs::write(
                    &rt::path::join(&root, "alpha.txt"),
                    &"a".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(&rt::path::join(&root, "nested")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                // Windows has no std.sys.Fs link constructor, so the symlink entry appears only where /bin/sh runs.
                // Windows has no std.sys.Fs link constructor, so the symlink entry appears only where /bin/sh runs.
                let linked: bool =
                    rt::fs_ops_tests::run_sh_ok("ln -s alpha.txt \"$1/link.txt\"", &root.clone());
                {
                    assert!(linked);
                }
                if cfg!(target_os = "linux") {
                    assert!(rt::fs_ops_tests::run_sh_ok(
                        ": > \"$1/$(printf 'bad_\\377.bin')\"",
                        &root.clone()
                    ));
                }
                let expected: Vec<DirEntry> = match rt::sys::fs::list(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let expected_len: u64 = if linked { 3 } else { 2 };
                assert_eq!(expected.len() as u64, expected_len);
                let dir: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
                let dir = &mut *dir_scope;
                // Relative fstatat leaves the directory cursor at offset 0.
                // Relative fstatat leaves the directory cursor at offset 0.
                let _ = match dir.fstatat("alpha.txt", rt::os::AT_SYMLINK_NOFOLLOW) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut got: Vec<DirEntry> = match dir.list_dir() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(got.len() as u64, expected_len);
                rt::fs_ops_tests::sort_entries(&mut got);
                for i in 0..expected_len {
                    assert!(
                        got[i as usize].name == expected[i as usize].name
                            && got[i as usize].kind == expected[i as usize].kind
                    );
                }
                // Cursor is now at EOF on the same descriptor.
                // Cursor is now at EOF on the same descriptor.
                assert_eq!(
                    (match dir.list_dir() {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .len() as u64,
                    0
                );
                // list_dir_into appends after existing items without clobbering them.
                // list_dir_into appends after existing items without clobbering them.
                let dir2: DirFd = match rt::DirFd::open_dir_nofollow(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut dir2_scope = Scoped::new(dir2, rt::DirFd::close_quiet);
                let dir2 = &mut *dir2_scope;
                let mut buf: Vec<DirEntry> = vec![DirEntry {
                    name: Str::lit("sentinel"),
                    kind: FileKind::Other,
                    hidden: false,
                }];
                match dir2.list_dir_into(&mut buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(buf.len() as u64 == expected_len + 1 && buf[0].name == "sentinel");
                Ok(())
            };
            let _ = match 'try_3: {
                match rt::os::remove_all(&root.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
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

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn remove_all_deletes_depth_260_directory_tree_with_bounded_open_dirfds_and_never_follows_deep_symlinks()
 {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::SystemFs::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_rm_deep")?;
            let ext: Str = rt::os::temp_dir("/tmp", "b2_rm_deep_ext")?;
            let end_1__ = 'defer_1: {
                let survivor: Str = rt::path::join(&ext, "keep.txt");
                match rt::sys::fs::write(&survivor, &"safe".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut deep: Str = root.clone();
                let mut mid64: Str = Str::new();
                let mut mid130: Str = Str::new();
                let mut mid200: Str = Str::new();
                for d in 1u64..261 {
                    deep.push_str("/d");
                    if d == 64 {
                        mid64 = deep.clone();
                    } else if d == 130 {
                        mid130 = deep.clone();
                    } else if d == 200 {
                        mid200 = deep.clone();
                    }
                }
                match rt::os::mkdir_all(&deep) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(&rt::path::join(&root, "f0.txt"), &"0".as_bytes().to_vec())
                {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::path::join(&mid64, "f64.txt"),
                    &"64".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::path::join(&mid130, "f130.txt"),
                    &"130".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::path::join(&mid200, "f200.txt"),
                    &"200".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::path::join(&deep, "f260.txt"),
                    &"260".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                // Sibling branch right at the 64-fd boundary and a deep symlink pointing outside root.
                // Sibling branch right at the 64-fd boundary and a deep symlink pointing outside root.
                match rt::os::mkdir_all(&rt::path::join(&mid64, "side/a/b")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::path::join(&mid64, "side/a/b/leaf.txt"),
                    &"s".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                {
                    let sym_path: Str = rt::path::join(&mid130, "escape");
                    assert!(rt::fs_ops_tests::run_sh_ok(
                        &rt::text(&[&"ln -s \"", &ext, &"\" \"$1\""]),
                        &sym_path
                    ));
                }
                let fds_before: u64 = if cfg!(target_os = "linux") {
                    (match rt::sys::fs::list("/proc/self/fd") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .len() as u64
                } else {
                    0
                };
                match rt::os::remove_all(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                if cfg!(target_os = "linux") {
                    let fds_after: u64 = (match rt::sys::fs::list("/proc/self/fd") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .len() as u64;
                    assert_eq!(fds_after, fds_before);
                }
                assert!(
                    !(match rt::os::exists(&root) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                assert!(
                    (match rt::os::exists(&survivor) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                Ok(())
            };
            {
                let _ = match 'try_3: {
                    match rt::os::remove_all(&root.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(0i32)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
                let _ = match 'try_4: {
                    match rt::os::remove_all(&ext.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(0i32)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
            }
            end_1__
        }
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn remove_all_removes_non_utf_8_dirent_at_depth_64_without_looping() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_rm_deep_nonutf8")?;
            let end_1__ = 'defer_1: {
                let mut d64: Str = root.clone();
                for _d in 0u64..64 {
                    d64.push_str("/d");
                }
                match rt::os::mkdir_all(&d64) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::path::join(&d64, "good.txt"),
                    &"ok".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(rt::fs_ops_tests::run_sh_ok(
                    ": > \"$1/$(printf 'bad_\\377.txt')\"",
                    &d64.clone()
                ));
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
            let _rm: bool = rt::fs_ops_tests::run_sh_ok("rm -rf \"$1\"", &root.clone());
            end_1__
        }
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn ensure_parent_rejects_embedded_nul_without_creating_dirs_and_handles_file_collisions_and_symlinks()
 {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_parent_edge")?;
        let end_1__ = 'defer_1: {
            let nul_dir: Str = rt::path::join(&root, "never_created");
            let mut nul_path: Str = nul_dir.clone();
            nul_path.push_str("/bad\0leaf");
            let nul_code: i32 = match 'try_2: {
                match rt::fs_ops::ensure_parent(&nul_path) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(nul_code, libc::EINVAL);
            assert!(
                !(match rt::os::exists(&nul_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            let bare_nul: i32 = match 'try_3: {
                match rt::fs_ops::ensure_parent("bare\0name") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(bare_nul, libc::EINVAL);
            let blocker: Str = rt::path::join(&root, "blocker.txt");
            let payload: Vec<u8> = "x".as_bytes().to_vec();
            {
                match rt::fs_ops::write_atomic(&blocker, &payload) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
            }
            let collide: i32 = match 'try_4: {
                match rt::fs_ops::ensure_parent(&rt::path::join(&blocker, "child.txt")) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(collide, libc::EEXIST);
            {
                let real_sub: Str = rt::path::join(&root, "real_sub");
                match rt::os::mkdir_all(&real_sub) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(rt::fs_ops_tests::run_sh_ok(
                    "ln -s real_sub \"$1/link_sub\"",
                    &root.clone()
                ));
                match rt::fs_ops::ensure_parent(&rt::path::join(&root, "link_sub/nested/out.txt")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    (match rt::os::exists(&rt::path::join(&real_sub, "nested")) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                Ok(())
            }
        };
        let _ = match 'try_5: {
            match rt::os::remove_all(&root.clone()) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(0i32)
        } {
            Ok(v) => v,
            Err(Errno { .. }) => 0,
        };
        end_1__
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn fs_read_text_rejects_missing_dir_nul_and_dangling_symlinks_and_reads_multi_chunk_files() {
    rt::testing::check(|| {
        {
            let _layer_9 = rt::sys::SystemFs::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_rto_edge")?;
            let end_1__ = 'defer_1: {
                let miss: Str = rt::path::join(&root, "no_such.txt");
                assert!(
                    (match 'try_2: {
                        let _ = match rt::sys::fs::read_text(&miss) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(rt::OneOf2::A(IoError { .. })) => true,
                        Err(rt::OneOf2::B(Malformed { .. })) => false,
                    })
                );
                let mut miss_buf: Bytes = Bytes::new();
                let a0: u64 = heap_allocs();
                let missed: bool = match 'try_3: {
                    match rt::os::read_file(&miss, &mut miss_buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => true,
                };
                let a1: u64 = heap_allocs();
                assert!(missed && a1 == a0);
                // Directory and embedded NUL paths fail.
                // Directory and embedded NUL paths fail.
                assert!(
                    (match 'try_4: {
                        let _ = match rt::sys::fs::read_text(&root) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(rt::OneOf2::A(IoError { .. })) => true,
                        Err(rt::OneOf2::B(Malformed { .. })) => false,
                    })
                );
                assert!(
                    (match 'try_5: {
                        let _ = match rt::sys::fs::read_text("bad\0path") {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(rt::OneOf2::A(IoError { .. })) => true,
                        Err(rt::OneOf2::B(Malformed { .. })) => false,
                    })
                );
                // Multi-chunk (>4096 bytes) regular file plus valid and dangling symlinks.
                // Multi-chunk (>4096 bytes) regular file plus valid and dangling symlinks.
                let mut big: Str = Str::with_capacity(12288);
                for _i in 0u64..768 {
                    big.push_str("0123456789abcdef");
                }
                let big_path: Str = rt::path::join(&root, "big.txt");
                let big_bytes: Vec<u8> = big.as_bytes().to_vec();
                {
                    match rt::fs_ops::write_atomic(&big_path, &big_bytes) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&big_path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    &*big
                );
                {
                    assert!(rt::fs_ops_tests::run_sh_ok(
                        "ln -s big.txt \"$1/good_link\" && ln -s gone.txt \"$1/bad_link\"",
                        &root.clone()
                    ));
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&rt::path::join(&root, "good_link")) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }),
                        &*big
                    );
                    assert!(
                        (match 'try_7: {
                            let _ = match rt::sys::fs::read_text(&rt::path::join(&root, "bad_link"))
                            {
                                Ok(v) => v,
                                Err(e) => break 'try_7 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(rt::OneOf2::A(IoError { .. })) => true,
                            Err(rt::OneOf2::B(Malformed { .. })) => false,
                        })
                    );
                    Ok(())
                }
            };
            let _ = match 'try_8: {
                match rt::os::remove_all(&root.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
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

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn write_atomic_cleans_up_temp_files_on_failure_and_replaces_symlinks_without_touching_target() {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::SystemFs::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_atomic_edge")?;
            let end_1__ = 'defer_1: {
                let body: Vec<u8> = "new".as_bytes().to_vec();
                let sub: Str = rt::path::join(&root, "as_dir");
                match rt::os::mkdir_all(&sub) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let dir_err: i32 = match 'try_2: {
                    {
                        match rt::fs_ops::write_atomic(&sub, &body) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                    }
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert!(
                    (dir_err == libc::EISDIR
                        || dir_err == libc::ENOTEMPTY
                        || dir_err == libc::EEXIST)
                );
                // No leftover `.as_dir.heme-tmp-*` sibling file in `root`.
                // No leftover `.as_dir.heme-tmp-*` sibling file in `root`.
                assert_eq!(
                    (match rt::sys::fs::list(&root) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .len() as u64,
                    1
                );
                {
                    let target: Str = rt::path::join(&root, "target.txt");
                    let orig: Vec<u8> = "orig".as_bytes().to_vec();
                    {
                        match rt::fs_ops::write_atomic(&target, &orig) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                    }
                    let link: Str = rt::path::join(&root, "link.txt");
                    assert!(rt::fs_ops_tests::run_sh_ok(
                        "ln -s target.txt \"$1/link.txt\"",
                        &root.clone()
                    ));
                    {
                        match rt::fs_ops::write_atomic(&link, &body) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                    }
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&link) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }),
                        "new"
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }),
                        "orig"
                    );
                }
                let empty_err: i32 = match 'try_3: {
                    {
                        match rt::fs_ops::write_atomic("", &body) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                    }
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(empty_err, libc::ENOENT);
                Ok(())
            };
            let _ = match 'try_4: {
                match rt::os::remove_all(&root.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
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

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn walk_dir_lists_cyclic_and_dangling_symlinks_without_following_them_and_handles_trailing_slash() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();

        let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_walk_sym")?;
        let end_1__ = 'defer_1: {
            match rt::os::mkdir_all(&rt::path::join(&root, "sub")) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::fs::write(
                &rt::path::join(&root, "sub/a.txt"),
                &"a".as_bytes().to_vec(),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(rt::fs_ops_tests::run_sh_ok(
                "ln -s .. \"$1/sub/self_loop\" && ln -s no_target \"$1/dangling\"",
                &root.clone()
            ));
            let got: Vec<WalkEntry> = match rt::fs_ops::walk_dir(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(got.len() as u64, 4);
            assert!(
                got[0].path == rt::path::join(&root, "dangling")
                    && !got[0].is_dir
                    && got[0].depth == 1
            );
            assert!(
                got[1].path == rt::path::join(&root, "sub") && got[1].is_dir && got[1].depth == 1
            );
            assert!(
                got[2].path == rt::path::join(&root, "sub/a.txt")
                    && !got[2].is_dir
                    && got[2].depth == 2
            );
            assert!(
                got[3].path == rt::path::join(&root, "sub/self_loop")
                    && !got[3].is_dir
                    && got[3].depth == 2
            );
            let with_slash: Str = rt::str_concat(&root, "/");
            let got_slash: Vec<WalkEntry> = match rt::fs_ops::walk_dir(&with_slash) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(got_slash.len() as u64, 4);
            assert_eq!(&*got_slash[0].path, &*rt::path::join(&root, "dangling"));
            assert_eq!(&*got_slash[2].path, &*rt::path::join(&root, "sub/a.txt"));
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
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn walk_dir_skips_eperm_on_a_child_but_propagates_it_on_the_root() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::fs::Empty::provide();

        {
            let _layer_1 = rt::WalkPermFs::provide();

            let report = rt::fs_ops::walk_dir_report("root")?;
            let want = rt::path::join_in(rt::path::host_flavor(), "root", "locked");
            assert_eq!(report.skipped.len() as u64, 1);
            assert_eq!(&*report.skipped[0], &*want);
            assert!(
                matches!(rt::fs_ops::walk_dir("locked"), Err(e) if e.kind == IoKind::NotPermitted)
            );
            Ok(())
        }
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn walk_dir_skips_a_child_directory_permission_denies_and_names_it_in_the_report() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::SystemFs::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_walk_denied")?;
            let open_dir: Str = rt::path::join(&root, "open");
            let locked: Str = rt::path::join(&root, "locked");
            rt::os::mkdir_all(&open_dir)?;
            rt::os::mkdir_all(&locked)?;
            {
                let body: Vec<u8> = "x".as_bytes().to_vec();
                rt::fs_ops::write_atomic(&rt::path::join(&root, "top.txt"), &body)?;
                rt::fs_ops::write_atomic(&rt::path::join(&open_dir, "kept.txt"), &body)?;
                rt::fs_ops::write_atomic(&rt::path::join(&locked, "hidden.txt"), &body)?;
            }
            // chmod 000 makes the child unlistable; the defer restores it so the tree removes.
            // chmod 000 makes the child unlistable; the defer restores it so the tree removes.
            let shut: bool = rt::fs_ops_tests::run_sh_ok("chmod 000 \"$1\"", &locked);
            let end_1__ = 'defer_1: {
                assert!(shut);
                // A privileged host (root) still lists it: the case under test does not exist there.
                // A privileged host (root) still lists it: the case under test does not exist there.
                let still_listable: bool = match 'try_2: {
                    let _ = match rt::sys::fs::list(&locked) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                };
                if still_listable {
                    break 'defer_1 Ok(());
                }
                let got: Vec<WalkEntry> = match rt::fs_ops::walk_dir(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(got.len() as u64, 4);
                assert!(got[0].path == locked && got[0].is_dir && got[0].depth == 1);
                assert!(got[1].path == open_dir && got[1].is_dir);
                assert!(got[2].path == rt::path::join(&open_dir, "kept.txt") && !got[2].is_dir);
                assert!(got[3].path == rt::path::join(&root, "top.txt") && !got[3].is_dir);
                let report: WalkReport = match rt::fs_ops::walk_dir_report(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(report.entries.len() as u64, 4);
                assert!(report.skipped.len() == 1 && report.skipped[0] == locked);
                Ok(())
            };
            {
                let _ = rt::fs_ops_tests::run_sh_ok("chmod 700 \"$1\"", &locked);
                let _ = match 'try_3: {
                    match rt::os::remove_all(&root.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(0i32)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
            }
            end_1__
        }
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn ensure_parent_warm_fast_path_avoids_heap_allocations_and_handles_255_byte_parents() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_parent_zero_alloc")?;
        let end_1__ = 'defer_1: {
            let target: Str = rt::path::join(&root, "existing/sub/leaf.txt");
            match rt::fs_ops::ensure_parent(&target) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::fs_ops_tests::ensure_parent_warm_zero_alloc(&target) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                (match rt::os::exists(&rt::path::join(&root, "existing/sub")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            let mut deep: Str = root.clone();
            for _i in 0u64..16 {
                deep.push_str("/segment_0123456789");
            }
            assert!(deep.len() > 255);
            let deep_target: Str = rt::path::join(&deep, "leaf.txt");
            match rt::fs_ops::ensure_parent(&deep_target) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                (match rt::os::exists(&deep) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            match rt::fs_ops::ensure_parent(&deep_target) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            Ok(())
        };
        let _ = match 'try_3: {
            match rt::os::remove_all(&root.clone()) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(0i32)
        } {
            Ok(v) => v,
            Err(Errno { .. }) => 0,
        };
        end_1__
    });
}

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn walk_dir_with_trailing_slash_avoids_cloning_the_directory_prefix() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_fs_ops_walk_prefix_alloc")?;
            let end_1__ = 'defer_1: {
                assert!(root.len() > 23);
                match rt::sys::fs::write(
                    &rt::path::join(&root, "item.txt"),
                    &"x".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let with_slash: Str = rt::str_concat(&root, "/");
                // Warm once before counting so any one-time table or cache initialization is excluded.
                // Warm once before counting so any one-time table or cache initialization is excluded.
                let _w = match rt::fs_ops::walk_dir(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let a0: u64 = heap_allocs();
                let no_slash_got: Vec<WalkEntry> = match rt::fs_ops::walk_dir(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let a1: u64 = heap_allocs();
                let b0: u64 = heap_allocs();
                let slash_got: Vec<WalkEntry> = match rt::fs_ops::walk_dir(&with_slash) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let b1: u64 = heap_allocs();
                assert!(no_slash_got.len() == 1 && slash_got.len() == 1);
                assert_eq!(&*slash_got[0].path, &*no_slash_got[0].path);
                assert!(b1 - b0 < a1 - a0);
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

// std/fs_ops_tests.blood
#[test]
#[cfg(test)]
fn fs_read_text_and_read_text_os_round_trip_sso_edges_utf_8_multi_kb_and_reject_invalid_utf_8() {
    rt::testing::check(|| {
        {
            let _layer_9 = rt::sys::SystemFs::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_fs_read_text_zc")?;
            let end_1__ = 'defer_1: {
                let p: Str = rt::path::join(&root, "sample.txt");
                let p_os: OsPath = rt::OsPath::from_str(&p);
                // Empty and 1..=25 ASCII boundary (around 23-byte SSO threshold).
                // Empty and 1..=25 ASCII boundary (around 23-byte SSO threshold).
                for n in 0u64..26 {
                    let mut b: Bytes = Bytes::with_capacity(n as usize);
                    for i in 0u64..n {
                        rt::push_byte(&mut b, (97 + (i % 26)) as u8);
                    }
                    match rt::fs_ops::write_atomic(&p, &b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let want: Str = match rt::bytes_into_str(b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&p) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }),
                        &*want
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text_os(&p_os) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }),
                        &*want
                    );
                }
                // Multi-KB mixed ASCII + multibyte UTF-8.
                // Multi-KB mixed ASCII + multibyte UTF-8.
                let mut big: Bytes = Bytes::with_capacity(16384);
                for _i in 0u64..256 {
                    rt::push_bytes(
                        &mut big,
                        "line: café λ 世界 🚀 0123456789abcdef\n".as_bytes(),
                    );
                }
                match rt::fs_ops::write_atomic(&p, &big) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let big_want: Str = match rt::bytes_into_str(big) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&p) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    &*big_want
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text_os(&p_os) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    &*big_want
                );
                // Invalid UTF-8 at start, middle, and end fails Malformed at exact offset without leaking.
                // Invalid UTF-8 at start, middle, and end fails Malformed at exact offset without leaking.
                let bad_cases: [Vec<u8>; 3] = [
                    vec![0xff, 97, 98],
                    vec![97, 98, 0xc3, 0x28, 99],
                    vec![97, 98, 99, 0xe2, 0x82],
                ];
                let bad_offs: [u64; 3] = [0, 3, 5];
                for idx in 0u64..3 {
                    match rt::sys::fs::write(&p, &rt::clone_vec(&bad_cases[idx as usize])) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let got_err: Option<u64> = match 'try_6: {
                        let _ = match rt::sys::fs::read_text(&p) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(rt::OneOf2::B(Malformed { at })) => Some(at),
                        Err(rt::OneOf2::A(IoError { .. })) => None,
                    };
                    assert!(got_err == Some(bad_offs[idx as usize]));
                    let got_os_err: Option<u64> = match 'try_7: {
                        let _ = match rt::sys::fs::read_text_os(&p_os) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(rt::OneOf2::B(Malformed { at })) => Some(at),
                        Err(rt::OneOf2::A(IoError { .. })) => None,
                    };
                    assert!(got_os_err == Some(bad_offs[idx as usize]));
                }
                Ok(())
            };
            let _ = match 'try_8: {
                match rt::os::remove_all(&root) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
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
