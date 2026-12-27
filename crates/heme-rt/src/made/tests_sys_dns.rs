//! Translated from `std.tests.sys_dns`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/dns_tests.blood
#[test]
#[cfg(test)]
fn addrinfo_layout_captures_linux_darwin_and_win64_addrinfoa_ai_addr_and_ai_canonname_offsets() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<CAddrInfo>() as u64, 48);
        assert_eq!(std::mem::align_of::<CAddrInfo>() as u64, 8);
        let linux = rt::sys::addrinfo_layout_for_os(Os::Linux);
        let darwin = rt::sys::addrinfo_layout_for_os(Os::MacOs);
        let windows = rt::sys::addrinfo_layout_for_os(Os::Windows);
        let wasm = rt::sys::addrinfo_layout_for_os(Os::Wasm);
        assert!(linux.size == 48 && darwin.size == 48 && windows.size == 48);
        assert!(linux.flags_off == 0 && darwin.flags_off == 0 && windows.flags_off == 0);
        assert!(linux.family_off == 4 && darwin.family_off == 4 && windows.family_off == 4);
        assert!(linux.socktype_off == 8 && darwin.socktype_off == 8 && windows.socktype_off == 8);
        assert!(
            linux.protocol_off == 12 && darwin.protocol_off == 12 && windows.protocol_off == 12
        );
        assert!(linux.addrlen_off == 16 && darwin.addrlen_off == 16 && windows.addrlen_off == 16);
        assert!(linux.addr_off == 24 && linux.canonname_off == 32);
        assert!(darwin.canonname_off == 24 && darwin.addr_off == 32);
        assert!(windows.canonname_off == 24 && windows.addr_off == 32);
        assert!(wasm == darwin);
        assert!(linux.next_off == 40 && darwin.next_off == 40 && windows.next_off == 40);
        assert!(rt::sys::addrinfo_layout() == rt::sys::addrinfo_layout_for_os(target_os()));
        Ok(())
    });
}

// std/sys/dns_tests.blood
#[test]
#[cfg(test)]
fn o_nofollow_and_o_directory_match_darwin_linux_x86_64_and_linux_arm64_constants() {
    rt::testing::check(|| {
        assert_eq!(rt::os::o_nofollow_for(false, CpuArch::Aarch64), 256);
        assert_eq!(rt::os::o_nofollow_for(false, CpuArch::X86_64), 256);
        assert_eq!(rt::os::o_nofollow_for(true, CpuArch::X86_64), 131072);
        assert_eq!(rt::os::o_nofollow_for(true, CpuArch::Aarch64), 32768);
        assert_eq!(
            rt::os::o_nofollow(),
            rt::os::o_nofollow_for(cfg!(target_os = "linux"), rt::os::host_cpu())
        );
        assert_eq!(rt::os::o_directory_for(false, CpuArch::Aarch64), 1048576);
        assert_eq!(rt::os::o_directory_for(false, CpuArch::X86_64), 1048576);
        assert_eq!(rt::os::o_directory_for(true, CpuArch::X86_64), 65536);
        assert_eq!(rt::os::o_directory_for(true, CpuArch::Aarch64), 16384);
        assert_eq!(
            rt::os::o_directory(),
            rt::os::o_directory_for(cfg!(target_os = "linux"), rt::os::host_cpu())
        );
        Ok(())
    });
}

// std/sys/dns_tests.blood
#[test]
#[cfg(test)]
fn std_os_o_nofollow_opens_a_regular_file_and_rejects_a_symlink_with_eloop() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();
        let _layer_4 = rt::sys::SystemProcess::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_dns_nofollow")?;
        let end_1__ = 'defer_1: {
            let target: Str = rt::path::join(&dir, "real.txt");
            let link: Str = rt::path::join(&dir, "link.txt");
            match rt::sys::write_text(&target, "ok") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut cmd: Command = rt::sys::command("ln");
            rt::sys::arg(&mut cmd, "-s");
            rt::sys::arg(&mut cmd, &target);
            rt::sys::arg(&mut cmd, &link);
            let out: Output = match rt::sys::process::run_status(&cmd) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(out.status == Exit::Code(0));
            let fd: Fd = match rt::os::open(&target, rt::os::O_RDONLY | rt::os::o_nofollow(), 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::close(fd) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let err_code: i32 = match 'try_2: {
                let bad: Fd = match rt::os::open(&link, rt::os::O_RDONLY | rt::os::o_nofollow(), 0)
                {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                rt::os::close_quiet(bad);
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(err_code, libc::ELOOP);
            Ok(())
        };
        let _ = rt::sys::dns_tests::remove_dir_best_effort(&dir);
        end_1__
    });
}

// std/sys/dns_tests.blood
#[test]
#[cfg(test)]
fn stdio_is_tty_reports_false_on_negative_and_regular_file_fds_and_supports_fake_layers() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::SystemFs::provide();
            let _layer_3 = rt::sys::SystemStdio::provide();

            assert!(!rt::sys::stdio::is_tty(-1));
            let dir: Str = rt::os::temp_dir("/tmp", "b2_stdio_tty")?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let path: Str = rt::path::join(&dir, "plain.txt");
                    match rt::sys::write_text(&path, "x") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let fd: Fd = match rt::os::open(&path, rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let raw: i32 = fd.raw;
                    let regular_tty: bool = rt::sys::stdio::is_tty(raw);
                    match rt::os::close(fd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(!regular_tty);
                })
            };
            let _ = rt::sys::dns_tests::remove_dir_best_effort(&dir);
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let _layer_4 = rt::StubTtyStdio::provide();

            assert!(!rt::sys::stdio::is_tty(0));
            assert!(rt::sys::stdio::is_tty(1));
            assert!(!rt::sys::stdio::is_tty(2));
            Ok(())
        }
    });
}

// std/sys/dns_tests.blood
#[test]
#[cfg(test)]
fn timeout_ms_treats_a_negative_second_as_an_expired_deadline_not_a_partial_duration() {
    rt::testing::check(|| {
        assert_eq!(
            rt::os::timeout_ms(Some(Timespec {
                sec: -5,
                nsec: 500_000_000
            })),
            0
        );
        assert_eq!(rt::os::timeout_ms(Some(Timespec { sec: -1, nsec: 0 })), 0);
        assert_eq!(rt::os::timeout_ms(Some(Timespec { sec: 0, nsec: 0 })), 0);
        assert_eq!(rt::os::timeout_ms(Some(Timespec { sec: 0, nsec: 1 })), 1);
        assert_eq!(rt::os::timeout_ms(Some(Timespec { sec: 2, nsec: 0 })), 2000);
        assert_eq!(
            rt::os::timeout_ms(Some(Timespec {
                sec: -1,
                nsec: 999_999_999
            })),
            0
        );
        assert_eq!(rt::os::timeout_ms(None), -1);
        Ok(())
    });
}
