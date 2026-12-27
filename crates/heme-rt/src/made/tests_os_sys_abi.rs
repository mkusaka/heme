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

// std/os/sys_abi_tests.blood
#[test]
#[cfg(test)]
fn win_abi_probe_source_covers_every_win64_and_arm64_pal_struct_and_sdk_constant() {
    rt::testing::check(|| {
        let src: Str = rt::win_abi_probe_source();
        let rows: u64 = rt::abi_row_count(&src);
        assert!(rows >= 390);
        // Every live std.os.E* constant in ERRNO_ROWS matches ERRNO_SPECS at the exact same index.
        // Every live std.os.E* constant in ERRNO_ROWS matches ERRNO_SPECS at the exact same index.
        assert_eq!(
            (*rt::ERRNO_ROWS).len() as u64,
            (*rt::ERRNO_SPECS).len() as u64
        );
        let mut errno_aligned: bool = true;
        for i in 0..(*rt::ERRNO_ROWS).len() as u64 {
            let want: i32 = if cfg!(target_os = "linux") {
                (*rt::ERRNO_SPECS)[i as usize].linux
            } else {
                (*rt::ERRNO_SPECS)[i as usize].macos
            };
            if (*rt::ERRNO_ROWS)[i as usize].name != (*rt::ERRNO_SPECS)[i as usize].name
                || (*rt::ERRNO_ROWS)[i as usize].code != want
            {
                errno_aligned = false;
            }
        }
        assert!(errno_aligned);
        // Every required Windows SDK header is included in Winsock2-before-Windows order.
        // Every required Windows SDK header is included in Winsock2-before-Windows order.
        let headers: [Str; 9] = [
            Str::lit("#include <winsock2.h>"),
            Str::lit("#include <ws2tcpip.h>"),
            Str::lit("#include <mstcpip.h>"),
            Str::lit("#include <windows.h>"),
            Str::lit("#include <winioctl.h>"),
            Str::lit("#include <wincrypt.h>"),
            Str::lit("#include <bcrypt.h>"),
            Str::lit("#include <winternl.h>"),
            Str::lit("#include <errno.h>"),
        ];
        let mut all_headers: bool = true;
        for i in 0..headers.len() as u64 {
            if !src.contains(&*headers[i as usize]) {
                all_headers = false;
            }
        }
        assert!(all_headers);
        // Every required Windows PAL struct appears in the generated _Static_assert suite.
        // Every required Windows PAL struct appears in the generated _Static_assert suite.
        let structs: [Str; 31] = [
            Str::lit("WSAPOLLFD"),
            Str::lit("WSADATA"),
            Str::lit("SOCKADDR_IN"),
            Str::lit("ADDRINFOA"),
            Str::lit("CERT_CONTEXT"),
            Str::lit("CERT_ENHKEY_USAGE"),
            Str::lit("CONSOLE_SCREEN_BUFFER_INFO"),
            Str::lit("INPUT_RECORD"),
            Str::lit("STARTUPINFOW"),
            Str::lit("STARTUPINFOEXW"),
            Str::lit("PROCESS_INFORMATION"),
            Str::lit("SECURITY_ATTRIBUTES"),
            Str::lit("JOBOBJECT_EXTENDED_LIMIT_INFORMATION"),
            Str::lit("JOBOBJECT_ASSOCIATE_COMPLETION_PORT"),
            Str::lit("OVERLAPPED"),
            Str::lit("OVERLAPPED_ENTRY"),
            Str::lit("BY_HANDLE_FILE_INFORMATION"),
            Str::lit("FILE_ID_INFO"),
            Str::lit("FILE_ID_128"),
            Str::lit("WIN32_FILE_ATTRIBUTE_DATA"),
            Str::lit("FILE_STANDARD_INFO"),
            Str::lit("WIN32_FIND_DATAW"),
            Str::lit("FILE_ID_BOTH_DIR_INFO"),
            Str::lit("FILE_RENAME_INFO"),
            Str::lit("FILE_DISPOSITION_INFO_EX"),
            Str::lit("FILE_BASIC_INFO"),
            Str::lit("SYSTEM_INFO"),
            Str::lit("FILETIME"),
            Str::lit("SYSTEMTIME"),
            Str::lit("UNICODE_STRING"),
            Str::lit("OBJECT_ATTRIBUTES"),
        ];
        let mut all_structs: bool = true;
        for i in 0..structs.len() as u64 {
            if !src.contains(&*structs[i as usize]) {
                all_structs = false;
            }
        }
        assert!(all_structs);
        // Every real production @repr(C) Blood struct size & alignment matches Win64 LLP64.
        // Every real production @repr(C) Blood struct size & alignment matches Win64 LLP64.
        assert!(
            std::mem::size_of::<WsaPollFd>() as u64 == 16
                && std::mem::align_of::<WsaPollFd>() as u64 == 8
        );
        assert!(
            std::mem::size_of::<WsaData>() as u64 == 408
                && std::mem::align_of::<WsaData>() as u64 == 8
        );
        assert_eq!(std::mem::size_of::<SockAddrIn>() as u64, 128);
        assert!(
            std::mem::size_of::<CAddrInfo>() as u64 == 48
                && std::mem::align_of::<CAddrInfo>() as u64 == 8
        );
        assert!(
            std::mem::size_of::<WinConsoleScreenBufferInfo>() as u64 == 22
                && std::mem::align_of::<WinConsoleScreenBufferInfo>() as u64 == 2
        );
        assert!(
            std::mem::size_of::<WinInputRecord>() as u64 == 20
                && std::mem::align_of::<WinInputRecord>() as u64 == 4
        );
        assert!(
            std::mem::size_of::<WinProcessInformation>() as u64 == 24
                && std::mem::align_of::<WinProcessInformation>() as u64 == 8
        );
        assert!(
            std::mem::size_of::<WinOverlapped>() as u64 == 32
                && std::mem::align_of::<WinOverlapped>() as u64 == 8
        );
        assert!(
            std::mem::size_of::<WinByHandleFileInfo>() as u64 == 52
                && std::mem::align_of::<WinByHandleFileInfo>() as u64 == 4
        );
        assert!(
            std::mem::size_of::<WinFileAttrData>() as u64 == 36
                && std::mem::align_of::<WinFileAttrData>() as u64 == 4
        );
        assert!(
            std::mem::size_of::<WinFileBasicInfo>() as u64 == 40
                && std::mem::align_of::<WinFileBasicInfo>() as u64 == 8
        );
        assert!(
            rt::WIN_FBI_SIZE == 40 && rt::WIN_FBI_OFF_CHANGE == 24 && rt::WIN_FBI_OFF_ATTRS == 32
        );
        assert!(src.contains("sizeof(FILE_BASIC_INFO) == 40ULL"));
        assert!(src.contains("offsetof(FILE_BASIC_INFO, ChangeTime) == 24ULL"));
        assert!(
            rt::WIN_FRI_OFF_FLAGS == 0
                && rt::WIN_FRI_OFF_ROOT == 8
                && rt::WIN_FRI_OFF_NAME_LEN == 16
                && rt::WIN_FRI_OFF_NAME == 20
        );
        assert!(
            rt::WIN_FILE_INFO_RENAME == 3
                && rt::NT_FILE_RENAME_INFORMATION == 10
                && rt::WIN_IOSB_SIZE == 16
        );
        assert!(src.contains("offsetof(FILE_RENAME_INFO, RootDirectory) == 8ULL"));
        assert!(src.contains("(unsigned int)(FileRenameInfo) == 3U"));
        assert!(src.contains("sizeof(IO_STATUS_BLOCK) == 16ULL"));
        assert!(
            rt::win_rename_info_words(1) == 3
                && rt::win_rename_info_words(2) == 4
                && rt::win_rename_info_words(6) == 5
        );
        let one_u: [u16; 1] = [0x0062];
        let mut one_w: [u64; 3] = [0u64; 3];
        rt::win_pack_rename_info_into(&mut one_w, 0x1122_3344_5566_7788, &one_u, 1);
        assert!(
            one_w[0] == 0 && one_w[1] == 0x1122_3344_5566_7788 && one_w[2] == 0x0000_0062_0000_0002
        );
        let two_u: [u16; 2] = [0x0066, 0x0032];
        let mut two_w: [u64; 4] = [0u64; 4];
        rt::win_pack_rename_info_into(&mut two_w, 0x42, &two_u, 2);
        assert!(
            two_w[0] == 0 && two_w[1] == 0x42 && two_w[2] == 0x0032_0066_0000_0004 && two_w[3] == 0
        );
        let six_u: [u16; 6] = [0x0064, 0x0031, 0x005F, 0x0072, 0x0065, 0x00E9];
        let mut six_w: [u64; 5] = [0u64; 5];
        rt::win_pack_rename_info_into(&mut six_w, 0x99, &six_u, 6);
        assert!(six_w[0] == 0 && six_w[1] == 0x99);
        assert_eq!(six_w[2], 0x0031_0064_0000_000C);
        assert_eq!(six_w[3], 0x00E9_0065_0072_005F);
        assert_eq!(six_w[4], 0);
        assert!(
            std::mem::size_of::<WinFileStandardInfo>() as u64 == 24
                && std::mem::align_of::<WinFileStandardInfo>() as u64 == 8
        );
        assert!(
            std::mem::size_of::<WinFileAttrTagInfo>() as u64 == 8
                && std::mem::align_of::<WinFileAttrTagInfo>() as u64 == 4
        );
        assert!(
            std::mem::size_of::<WinFindDataW>() as u64 == 592
                && std::mem::align_of::<WinFindDataW>() as u64 == 4
        );
        assert!(
            std::mem::size_of::<WinSystemInfo>() as u64 == 48
                && std::mem::align_of::<WinSystemInfo>() as u64 == 8
        );
        assert!(
            std::mem::size_of::<WinFileTime>() as u64 == 8
                && std::mem::align_of::<WinFileTime>() as u64 == 4
        );
        assert!(
            std::mem::size_of::<WinSystemTime>() as u64 == 16
                && std::mem::align_of::<WinSystemTime>() as u64 == 2
        );
        // Windows ADDRINFOA & SOCKADDR_IN layouts match Win64 LLP64.
        // Windows ADDRINFOA & SOCKADDR_IN layouts match Win64 LLP64.
        let wai: AddrInfoLayout = rt::sys::addrinfo_layout_for_os(Os::Windows);
        assert!(
            wai.size == 48
                && wai.addrlen_off == 16
                && wai.canonname_off == 24
                && wai.addr_off == 32
                && wai.next_off == 40
        );
        let sa: SockAddrIn = rt::os::sockaddr_in_for(2, 0, 0);
        assert!(sa.len == 2 && sa.family == 0);
        Ok(())
    });
}

// std/os/sys_abi_tests.blood
#[test]
#[cfg(test)]
fn android_bionic_addrinfo_puts_ai_canonname_before_ai_addr_under_the_linux_os_tag() {
    rt::testing::check(|| {
        let android = rt::linux_addrinfo_layout(0);
        assert!(android.size == 48 && android.addrlen_off == 16);
        assert!(android.canonname_off == 24 && android.addr_off == 32 && android.next_off == 40);
        assert!(android == rt::sys::addrinfo_layout_for_os(Os::MacOs));
        let linux = rt::linux_addrinfo_layout(1);
        assert!(linux.addr_off == 24 && linux.canonname_off == 32);
        Ok(())
    });
}

// std/os/sys_abi_tests.blood
#[test]
#[cfg(test)]
fn o_nofollow_for_and_o_directory_for_match_darwin_linux_x86_64_and_linux_aarch64_headers() {
    rt::testing::check(|| {
        assert_eq!(rt::os::o_nofollow_for(false, CpuArch::Aarch64), 256);
        assert_eq!(rt::os::o_nofollow_for(false, CpuArch::X86_64), 256);
        assert_eq!(rt::os::o_nofollow_for(true, CpuArch::X86_64), 131072);
        assert_eq!(rt::os::o_nofollow_for(true, CpuArch::Aarch64), 32768);
        assert_eq!(rt::os::o_directory_for(false, CpuArch::Aarch64), 1048576);
        assert_eq!(rt::os::o_directory_for(true, CpuArch::X86_64), 65536);
        assert_eq!(rt::os::o_directory_for(true, CpuArch::Aarch64), 16384);
        let lx: StatLayout = rt::sys::linux_stat_layout(CpuArch::X86_64);
        let la: StatLayout = rt::sys::linux_stat_layout(CpuArch::Aarch64);
        assert!(lx.nlink_at * 8 + lx.nlink_shift / 8 == 16 && lx.nlink_mask == 0xffffffffffffffff);
        assert!(la.nlink_at * 8 + la.nlink_shift / 8 == 20 && la.nlink_mask == 0xffffffff);
        assert!(lx.rdev_at * 8 == 40 && lx.rdev_mask == 0xffffffffffffffff);
        assert!(la.rdev_at * 8 == 32 && la.rdev_mask == 0xffffffffffffffff);
        assert!(lx.blocks_at * 8 == 64 && la.blocks_at * 8 == 64);
        assert!(lx.atime_at * 8 == 72 && la.atime_at * 8 == 72);
        assert!(lx.ctime_at * 8 == 104 && la.ctime_at * 8 == 104);
        let ws: StatLayout = rt::sys::wasi_stat_layout();
        assert!(ws.rdev_at * 8 == 40 && ws.rdev_mask == 0xffffffffffffffff);
        let mut sample: CStat = rt::sys::zero_stat();
        sample.words[rt::sys::stat_layout().rdev_at as usize] = 0x1234_5678_9abc_def0u64 as i64;
        let got_rdev: u64 = rt::sys::stat_rdev(sample);
        if cfg!(target_os = "macos") {
            assert_eq!(got_rdev, 0x9abc_def0);
        } else {
            assert_eq!(got_rdev, 0x1234_5678_9abc_def0);
        }
        let (da_off, da_sz): (u64, u64) =
            rt::posix_ucontext_sigmask_layout(false, CpuArch::Aarch64);
        let (dx_off, dx_sz): (u64, u64) = rt::posix_ucontext_sigmask_layout(false, CpuArch::X86_64);
        let (lx_off, lx_sz): (u64, u64) = rt::posix_ucontext_sigmask_layout(true, CpuArch::X86_64);
        let (la_off, la_sz): (u64, u64) = rt::posix_ucontext_sigmask_layout(true, CpuArch::Aarch64);
        assert!(da_off == 4 && da_sz == 4 && dx_off == 4 && dx_sz == 4);
        assert!(lx_off == 296 && lx_sz == 128 && la_off == 40 && la_sz == 128);
        assert!(
            rt::DARWIN_TERMIOS_SIZE == 72
                && rt::DARWIN_TERMIOS_CC_OFF == 32
                && rt::DARWIN_TERMIOS_NCCS == 20
                && rt::DARWIN_PENDIN == 0x2000_0000
        );
        assert!(rt::LINUX_PENDIN == 0x4000 && rt::LINUX_TIOCGPTN == 0x8004_5430);
        Ok(())
    });
}

// std/os/sys_abi_tests.blood
/// macOS reads `CLOCK_UPTIME_RAW` through `clock_gettime_nsec_np`, whose input is
/// `mach_absolute_time()` (~41 ns ticks on Apple Silicon, 1 ns TSC on Intel, and no coarser than
/// 1 us on any macOS runner), so consecutive reads advance without truncation to microseconds.
#[test]
#[cfg(test)]
fn darwin_monotonic_ns_advances_monotonically_with_sub_microsecond_resolution() {
    rt::testing::check(|| {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        let mut prev: u64 = rt::rt::monotonic_ns();
        assert!(prev != 0);
        let mut saw_sub_us: bool = false;
        for _i in 0u64..200000 {
            let now: u64 = rt::rt::monotonic_ns();
            assert!(now >= prev);
            let delta: u64 = now - prev;
            if delta > 0 && delta < 1000 {
                saw_sub_us = true;
                break;
            }
            prev = now;
        }
        assert!(saw_sub_us);
        Ok(())
    });
}
