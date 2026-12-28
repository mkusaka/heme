//! `apps/bwc/fixtures/mmap_table_user_tests.blood`.
use crate::*;

#[test]
fn user_package_calls_mmaptable_open_file_open_map_and_close_catching_std_os_errno_by_name() {
    rt::testing::check(|| {
        let mut b: MmapTableBuilder = rt::MmapTableBuilder::new();
        let mut k1: [u8; 32] = [0u8; 32];
        k1[0] = 7;
        b.add_u64(k1, 9001);
        let table_bytes: Bytes = b.finish()?;
        {
            let mut created_dir: Str = Str::new();
            {
                let dir: Str = rt::os::temp_dir("", "mmtbl-user-fixture")?;
                created_dir = dir.clone();
                let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                    rt::Flow::Value({
                        let file_path: Str = rt::path::join(&dir, "sample.bmtb");
                        {
                            let fd: Fd = match rt::os::open(
                                &file_path,
                                rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                                420,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                            };
                            let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
                            match rt::os::write_all(fd, &table_bytes) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                            };
                        }
                        let v: MmapTable = match rt::MmapTable::open_file(&file_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        };
                        let opened_val: u64 = v.lookup_u64(k1).unwrap_or(0);
                        let closed_ok: bool = match 'try_2: {
                            match v.close() {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            };
                            Ok(true)
                        } {
                            Ok(v) => v,
                            Err(Errno { .. }) => false,
                        };
                        assert!(opened_val == 9001 && closed_ok);
                        let rm: ReadMap = match rt::os::mmap_ro(&file_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        };
                        let v2: MmapTable = match rt::MmapTable::open_map(rm) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        };
                        let from_map_val: u64 = v2.lookup_u64(k1).unwrap_or(0);
                        let closed2_ok: bool = match 'try_3: {
                            match v2.close() {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            };
                            Ok(true)
                        } {
                            Ok(v) => v,
                            Err(Errno { .. }) => false,
                        };
                        assert!(from_map_val == 9001 && closed2_ok);
                        let missing_path: Str = rt::path::join(&dir, "missing.bmtb");
                        let missing_errno: i32 = match 'try_4: {
                            let v3: MmapTable = match rt::MmapTable::open_file(&missing_path) {
                                Ok(v) => v,
                                Err(e) => break 'try_4 Err(e),
                            };
                            match v3.close() {
                                Ok(v) => v,
                                Err(e) => break 'try_4 Err(rt::OneOf2::A(e)),
                            };
                            Ok(0)
                        } {
                            Ok(v) => v,
                            Err(rt::OneOf2::A(Errno { code })) => code,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        };
                        assert_eq!(missing_errno, libc::ENOENT);
                    })
                };
                let _ = rt::os::remove_all(&dir);
                match end_1__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => return v,
                }
            }
            let cleaned_errno: i32 = match 'try_5: {
                let leftover: Fd = match rt::os::open(&created_dir, rt::os::O_RDONLY, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                rt::os::close_quiet(leftover);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(cleaned_errno, libc::ENOENT);
            Ok(())
        }
    });
}
