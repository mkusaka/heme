//! Translated from `std.tests.os_poll_entry`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/poll_entry_tests.blood
#[test]
#[cfg(test)]
fn an_epoll_word_names_a_descriptor_and_a_tag_descriptor_0_included() {
    rt::testing::check(|| {
        let io: u64 = rt::os::ep_tag(7, 42).unwrap_or(0);
        let zero: u64 = rt::os::ep_tag(0, 1).unwrap_or(0);
        let top: u64 = rt::os::ep_tag(1073741823, 4294967295).unwrap_or(0);
        assert!(rt::os::ep_tag_fd(io) == 7 && rt::os::ep_tag_udata(io) == 42);
        assert!(rt::os::ep_tag_fd(zero) == 0 && rt::os::ep_tag_udata(zero) == 1);
        assert!(rt::os::ep_tag_fd(top) == 1073741823 && rt::os::ep_tag_udata(top) == 4294967295);
        Ok(())
    });
}

// std/os/poll_entry_tests.blood
#[test]
#[cfg(test)]
fn a_tag_past_32_bits_or_a_descriptor_past_30_bits_has_no_epoll_word() {
    rt::testing::check(|| {
        assert!(matches!(rt::os::ep_tag(7, 4294967296), None));
        assert!(matches!(rt::os::ep_tag(7, 0), Some(_)));
        assert!(matches!(rt::os::ep_tag(-1, 0), None));
        assert!(matches!(rt::os::ep_tag(1073741824, 0), None));
        Ok(())
    });
}

// std/os/poll_entry_tests.blood
#[test]
#[cfg(test)]
fn epoll_event_is_12_bytes_with_data_at_byte_4_on_x86_64_and_16_at_byte_8_on_aarch64() {
    rt::testing::check(|| {
        let x = rt::os::epoll_layout(CpuArch::X86_64);
        let a = rt::os::epoll_layout(CpuArch::Aarch64);
        assert!(x.stride * 4 == 12 && x.data_at * 4 == 4);
        assert!(a.stride * 4 == 16 && a.data_at * 4 == 8);
        Ok(())
    });
}

// std/os/poll_entry_tests.blood
#[test]
#[cfg(test)]
fn an_epoll_entry_writes_data_where_each_cpu_s_kernel_reads_it_and_the_buffer_reads_it_back() {
    rt::testing::check(|| {
        let data: u64 = 1073741891;
        let x = rt::os::ep_entry_for(CpuArch::X86_64, rt::os::EPOLLIN, data);
        let a = rt::os::ep_entry_for(CpuArch::Aarch64, rt::os::EPOLLIN, data);
        assert!(
            x.words[0] == rt::os::EPOLLIN
                && x.words[1] == (data & 4294967295) as u32
                && x.words[2] == (data >> 32) as u32
                && x.words[3] == 0
        );
        assert!(
            a.words[0] == rt::os::EPOLLIN
                && a.words[1] == 0
                && a.words[2] == (data & 4294967295) as u32
                && a.words[3] == (data >> 32) as u32
        );
        let mut xb: EpollEvents = EpollEvents { words: [0u32; 256] };
        let mut ab: EpollEvents = EpollEvents { words: [0u32; 256] };
        for i in 0u64..4 {
            xb.words[i as usize] = x.words[i as usize];
            ab.words[i as usize] = a.words[i as usize];
        }
        let xl = rt::os::epoll_layout(CpuArch::X86_64);
        let al = rt::os::epoll_layout(CpuArch::Aarch64);
        assert!(
            rt::os::ep_event_flags(xb, xl, 0) == rt::os::EPOLLIN
                && rt::os::ep_event_data(xb, xl, 0) == data
        );
        assert!(
            rt::os::ep_event_flags(ab, al, 0) == rt::os::EPOLLIN
                && rt::os::ep_event_data(ab, al, 0) == data
        );
        Ok(())
    });
}

// std/os/poll_entry_tests.blood
#[test]
#[cfg(test)]
fn uname_s_machine_field_names_its_cpu_in_place_in_both_kernels_spellings() {
    rt::testing::check(|| {
        assert!(
            rt::os::uts_arch(rt::os::poll_entry_tests::machine_name("x86_64"))
                == Some(CpuArch::X86_64)
        );
        assert!(
            rt::os::uts_arch(rt::os::poll_entry_tests::machine_name("amd64"))
                == Some(CpuArch::X86_64)
        );
        assert!(
            rt::os::uts_arch(rt::os::poll_entry_tests::machine_name("aarch64"))
                == Some(CpuArch::Aarch64)
        );
        assert!(
            rt::os::uts_arch(rt::os::poll_entry_tests::machine_name("arm64"))
                == Some(CpuArch::Aarch64)
        );
        assert!(rt::os::uts_arch(rt::os::poll_entry_tests::machine_name("riscv64")) == None);
        assert!(rt::os::uts_arch(rt::os::poll_entry_tests::machine_name("")) == None);
        Ok(())
    });
}

// std/os/poll_entry_tests.blood
#[test]
#[cfg(test)]
fn host_cpu_asks_the_kernel_once_and_the_cached_answer_shapes_a_stat_record() {
    rt::testing::check(|| {
        let asked: CpuArch = rt::os::host_cpu();
        assert!(rt::rt::host_cpu_word() != 0);
        assert!(rt::os::host_cpu() == asked);
        let st: CStat = rt::sys::stat_of(32768, 7);
        let meta: Stat = rt::sys::stat_meta(st);
        assert!(matches!(meta.kind, FileKind::File) && meta.len == 7 && meta.inode == 0);
        Ok(())
    });
}

// std/os/poll_entry_tests.blood
#[test]
#[cfg(test)]
fn linux_epoll_refuses_evfilt_timer_changes_deadlines_live_in_std_sys_timerheap() {
    rt::testing::check(|| {
        let arm: Kevent64 = rt::Kevent64::change(1, rt::os::EVFILT_TIMER, rt::os::EV_ADD, 77);
        assert!(
            arm.filter == rt::os::EVFILT_TIMER && arm.flags == rt::os::EV_ADD && arm.udata == 77
        );
        if cfg!(target_os = "linux") {
            {
                let ep: i32 = rt::raw::os::epoll_sys::epoll_create1(rt::os::EPOLL_CLOEXEC)?;
                let ep_fd: Fd = rt::os::from_raw(ep);
                let _ep_fd_guard = Scoped::new(ep_fd, rt::os::close_quiet);
                assert_eq!(rt::os::ep_apply(ep, arm), libc::EINVAL);
                assert_eq!(
                    rt::os::ep_apply(
                        ep,
                        rt::Kevent64::change(1, rt::os::EVFILT_TIMER, rt::os::EV_DELETE, 77)
                    ),
                    libc::EINVAL
                );
            }
        };
        Ok(())
    });
}
