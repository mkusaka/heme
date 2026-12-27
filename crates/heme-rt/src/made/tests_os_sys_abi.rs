//! Translated from `std.tests.os_sys_abi`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/sys_abi_tests.blood
#[test]
#[cfg(test)]
fn every_os_constant_and_host_struct_matches_the_host_s_c_system_headers() {
    rt::testing::check(|| {
        let src: Str = rt::abi_probe_source();
        let rows: u64 = rt::abi_row_count(&src);
        let min_rows: u64 = { 120 };
        assert!(rows >= min_rows);
        {
            let _layer_3 = rt::sys::SystemProcess::provide();

            let dir: Str = rt::os::temp_dir(&rt::abi_temp_root(), "b2_sys_abi")?;
            let c: Str = rt::path::join(&dir, "abi.c");
            let bytes: Vec<u8> = src.as_bytes().to_vec();
            rt::fs_ops::write_atomic(&c, &bytes)?;
            {
                let mut k: Command = rt::sys::command("cc");
                for &a in ["-x", "c", "-std=gnu11", "-w", "-fsyntax-only"].iter() {
                    rt::sys::arg(&mut k, a);
                }
                rt::sys::arg(&mut k, &c);
                let out: Output = rt::sys::process::run_status(&k)?;
                rt::os::remove_all(&dir)?;
                if !(out.status == Exit::Code(0)) {
                    {
                        let _layer_2 = rt::sys::SystemStdio::provide();

                        rt::sys::stdio::eprintln(&out.stderr);
                    }
                    return Err(AbiDrift { msg: out.stderr }.into());
                };
                Ok(())
            }
        }
    });
}
