//! Translated from `std.os_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SHELL_QUOTE_EMPTY_CONST: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::os::shell_quote(""));

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SHELL_QUOTE_ESCAPED_CONST: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::os::shell_quote("café 'naïve' 0123456789 'end'"));

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SHELL_QUOTE_PLAIN_CONST: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::os::shell_quote("1234567890123456789012345"));

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn shell_quote_empty_budget(x: &str) -> Str {
    let _budget = AllocBudget::new(0);
    rt::os::shell_quote(x)
}

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn shell_quote_single_alloc_budget(x: &str) -> Str {
    let _budget = AllocBudget::new(1);
    rt::os::shell_quote(x)
}

// std/os_tests.blood
#[cfg(test)]
/// Whether open descriptor `raw` is non-inheritable (`HANDLE_FLAG_INHERIT == 0` via
/// `GetHandleInformation` on Windows; `FD_CLOEXEC` via `fcntl(F_GETFD)` on POSIX).
#[cfg(test)]
pub(crate) fn fd_is_cloexec(raw: i32) -> Result<bool, Errno> {
    { Ok((rt::raw::os::libc::fcntl(raw, rt::os_tests::F_GETFD, 0)? & rt::os::FD_CLOEXEC) != 0) }
}

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn remove_all_quiet(path: &str) {
    let _ = rt::os::remove_all(path).ok();
}

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn write_file(path: &str, text: &str) -> Result<(), Errno> {
    let bytes: Vec<u8> = text.as_bytes().to_vec();
    rt::os::save_atomic(path, &bytes)
}

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_symlink(target: &str, link: &str) -> Result<(), IoError> {
    let mut cmd: Command = rt::sys::command("ln");
    rt::sys::arg(&mut cmd, "-s");
    rt::sys::arg(&mut cmd, target);
    rt::sys::arg(&mut cmd, link);
    let outs: Vec<Output> = {
        let _layer_1 = rt::sys::SystemProcess::provide();

        rt::sys::run_batch(&vec![cmd], 1)?
    };
    assert_eq!(outs.len() as u64, 1);
    assert!(matches!(outs[0].status, Exit::Code(0)));
    Ok(())
}

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn read_file_str(path: &str) -> Result<Str, rt::OneOf2<Errno, Malformed>> {
    let fd: Fd = rt::os::open(path, rt::os::O_RDONLY, 0).map_err(rt::OneOf2::A)?;
    let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
    let mut buf: Bytes = Bytes::with_capacity(64);
    let _n: u64 = rt::bytes::bytes_::read_from_fd(&mut buf, fd, 64).map_err(rt::OneOf2::A)?;
    Ok(bytes_to_str(&buf).map_err(rt::OneOf2::B)?)
}

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn bytes_match(b: &Bytes, want: &[u8]) -> bool {
    if b.len() != want.len() {
        return false;
    }
    for i in 0u64..want.len() as u64 {
        if b[i as usize] != want[i as usize] {
            return false;
        }
    }
    true
}

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn raw_env_buf(xs: &[u8]) -> RawEnvBuf {
    let mut b: RawEnvBuf = RawEnvBuf { bytes: [0u8; 32] };
    for i in 0u64..xs.len() as u64 {
        b.bytes[i as usize] = xs[i as usize];
    }
    b
}

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn wait_os_child(pid: i32) -> Result<i32, Errno> {
    let mut st: SpawnStatus = SpawnStatus { value: 0 };
    Ok(loop {
        let got: Attempt<i32> = match 'try_2: {
            Ok(Attempt::Done(
                match rt::raw::sys::os_raw_env_child::waitpid(pid, &mut st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted::<i32>(code),
        };
        if matches!(rt::os::settle(got)?, Some(..)) {
            break st.value;
        }
    })
}

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const OS_TEST_IS_WIN: bool = false;

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const OS_TEST_TARGET: Os = target_os();

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn os_prune_is_and_eq_guard(run_foreign: bool) -> bool {
    if target_os() == Os::Wasm {
        if run_foreign {
            let _ = rt::raw::sys::os_prune_wasm_only::probe();
        }
        return true;
    }
    if target_os() == Os::Windows {
        if run_foreign {
            let _ = rt::raw::sys::os_prune_windows_only::probe();
        }
        return true;
    }
    false
}

// std/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn os_prune_match_guard(run_foreign: bool) -> u8 {
    match target_os() {
        Os::Linux => {
            if run_foreign {
                let _ = rt::raw::sys::os_prune_linux_only::probe();
            }
            0
        }
        Os::MacOs => {
            if run_foreign {
                let _ = rt::raw::sys::os_prune_mac_os_only::probe();
            }
            1
        }
        _ => {
            if run_foreign {
                let _ = rt::raw::sys::os_prune_wasm_only::probe();
            }
            3
        }
    }
}

// std/os_tests.blood
#[cfg(test)]
/// POSIX `F_GETFD` (`1` on both Linux and Darwin, verified in `sys_abi_tests`).
#[cfg(test)]
pub const F_GETFD: i32 = 1;
