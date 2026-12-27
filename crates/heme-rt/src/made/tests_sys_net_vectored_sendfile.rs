//! Translated from `std.tests.sys_net_vectored_sendfile`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/net_vectored_sendfile_tests.blood
#[test]
#[cfg(test)]
fn fs_native_fd_answers_some_only_for_systemfs_host_descriptors() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_native_fd")?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let path: Str = rt::path::join(&dir, "n.bin");
                    match rt::sys::fs::write(&path, &vec![1, 2]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let f: Fd = match rt::sys::fs::open(&path, OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let native: bool = matches!(rt::sys::fs::native_fd(f), Some(..));
                    rt::sys::fs::close_quiet(f);
                    assert!(native);
                })
            };
            let _ = rt::os::remove_all(&dir).ok();
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let _layer_3 = rt::sys::MemFs::provide();

            rt::sys::fs::write("/m", &vec![1])?;
            let f: Fd = rt::sys::fs::open("/m", OpenHow::Read)?;
            let native: bool = matches!(rt::sys::fs::native_fd(f), Some(..));
            rt::sys::fs::close_quiet(f);
            assert!(!native);
        }
        {
            let _layer_4 = rt::sim::SimDisk::provide();
            let _layer_5 = rt::sys::SimFs::provide();

            rt::sys::fs::write("/s", &vec![1])?;
            let f: Fd = rt::sys::fs::open("/s", OpenHow::Read)?;
            let native: bool = matches!(rt::sys::fs::native_fd(f), Some(..));
            rt::sys::fs::close_quiet(f);
            assert!(!native);
            Ok(())
        }
    });
}
