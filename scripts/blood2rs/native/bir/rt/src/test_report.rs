//! Process boundary for the native test runner's single-dispatch protocol.

use crate::P;
use core::ffi::{CStr, c_char, c_int};
use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::IntoRawFd;
use std::path::{Path, PathBuf};

unsafe extern "C" {
    fn unsetenv(name: *const c_char) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn dprintf(fd: c_int, format: *const c_char, ...) -> c_int;
    fn _exit(status: c_int) -> !;
}

pub struct ReportEntry {
    pub index: u64,
    done: Option<PathBuf>,
    owner_pid: u32,
}

fn scalar(bytes: &[u8]) -> Option<u64> {
    if bytes.is_empty() {
        return None;
    }
    bytes.iter().try_fold(0u64, |value, &byte| {
        let digit = byte.checked_sub(b'0').filter(|&digit| digit <= 9)?;
        value.checked_mul(10)?.checked_add(u64::from(digit))
    })
}

#[cold]
fn argument_error(reason: &'static CStr) -> ! {
    // SAFETY: The format and reason are NUL-terminated C strings with static storage.
    // Native report entry does not run atexit handlers on malformed arguments.
    unsafe {
        dprintf(2, c"blood argument error: %s\n".as_ptr(), reason.as_ptr());
        _exit(2)
    }
}

/// Read the ordinary report invocation before any generated test body runs.
/// BIR admits only single-dispatch plans at this entry for now.
pub fn begin(argc: u64, argv: u64, done_env: &'static CStr) -> Result<ReportEntry, c_int> {
    if argc != 2 {
        argument_error(c"wrong CLI argument count");
    }
    let args = P::<*const c_char>::from_address(argv);
    let arg = args.element(1).read();
    // SAFETY: The C test entry supplies argc argument pointers, each pointing
    // to a live NUL-terminated string for the duration of startup.
    let param = unsafe { CStr::from_ptr(arg) };
    let Some(index) = scalar(param.to_bytes()) else {
        argument_error(c"invalid CLI scalar literal");
    };
    let env_key = OsStr::from_bytes(done_env.to_bytes());
    let raw_done = std::env::var_os(env_key);
    if raw_done.is_some() {
        // SAFETY: The name is a checked static C name. This executes at the
        // POSIX entry before guest code or guest workers can read/mutate env.
        if unsafe { unsetenv(done_env.as_ptr()) } != 0 {
            return Err(2);
        }
    }
    let done = raw_done
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    Ok(ReportEntry {
        index,
        done,
        owner_pid: std::process::id(),
    })
}

/// Called after the logical report dispatcher and normal native cleanup return.
/// A failed/aborted test, a fork child, or an existing file cannot claim success.
impl ReportEntry {
    /// A failed ordinary test exits before the successful entry's cleanup and marker.
    #[cold]
    pub fn fail(self, name: &str, errors: &[&str], tag: u64) -> ! {
        let error = error_at(errors, tag);
        let name = c_text(name);
        let error = c_text(error);
        crate::process::flush_c_streams();
        // SAFETY: Both bounded strings remain live for their precisions. The
        // format is static, and the unsigned long long argument matches %llu.
        unsafe {
            dprintf(
                2,
                c"blood failure: test %.*s returned error %.*s (tag %llu), propagated by '?' or 'fail'\n".as_ptr(),
                c_int::try_from(name.len()).unwrap_or(c_int::MAX),
                text_ptr(name),
                c_int::try_from(error.len()).unwrap_or(c_int::MAX),
                text_ptr(error),
                tag as core::ffi::c_ulonglong,
            );
            // Untaped test failure does not run C atexit or write a success marker.
            _exit(1)
        }
    }

    pub fn finish(self, result: u64, magic: &'static [u8]) -> c_int {
        let status = c_int::from(result != 0);
        if status == 0 && self.owner_pid == std::process::id() {
            if let Some(path) = self.done {
                let _ = write_done(&path, magic);
            }
        }
        status
    }
}

fn c_text(text: &str) -> &str {
    text.split_once('\0').map_or(text, |(prefix, _)| prefix)
}

fn text_ptr(text: &str) -> *const c_char {
    if text.is_empty() {
        c"".as_ptr()
    } else {
        text.as_ptr().cast()
    }
}

fn error_at<'a>(errors: &[&'a str], tag: u64) -> &'a str {
    tag.checked_sub(1)
        .and_then(|index| usize::try_from(index).ok())
        .and_then(|index| errors.get(index).copied())
        .unwrap_or("")
}

fn write_done(path: &Path, magic: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(magic)?;
    let fd = file.into_raw_fd();
    // SAFETY: into_raw_fd transfers the exclusively held live descriptor.
    if unsafe { close(fd) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_requires_success_and_the_original_process_and_never_overwrites() {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("blood-bir-report-test-{pid}"));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("done");
        let report = |owner_pid| ReportEntry {
            index: 0,
            done: Some(path.clone()),
            owner_pid,
        };
        assert_eq!(report(pid).finish(7, b"BLOOD_TEST_DONE1"), 1);
        assert_eq!(report(pid).finish(256, b"BLOOD_TEST_DONE1"), 1);
        assert_eq!(
            report(pid.wrapping_add(1)).finish(0, b"BLOOD_TEST_DONE1"),
            0
        );
        assert!(!path.exists());
        assert_eq!(report(pid).finish(0, b"BLOOD_TEST_DONE1"), 0);
        assert_eq!(std::fs::read(&path).unwrap(), b"BLOOD_TEST_DONE1");
        assert_eq!(report(pid).finish(0, b"replacement"), 0);
        assert_eq!(std::fs::read(&path).unwrap(), b"BLOOD_TEST_DONE1");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn native_failure_names_use_one_based_tags_and_c_string_boundaries() {
        let errors = ["pkg.First", "pkg.Second\0ignored"];
        assert_eq!(error_at(&errors, 0), "");
        assert_eq!(error_at(&errors, 1), "pkg.First");
        assert_eq!(c_text(error_at(&errors, 2)), "pkg.Second");
        assert_eq!(error_at(&errors, 3), "");
        assert_eq!(error_at(&errors, u64::MAX), "");
    }

    #[test]
    fn test_failure_exits_with_exact_c_diagnostic_and_no_marker() {
        const CHILD: &str = "BLOOD_BIR_REPORT_FAILURE_CHILD";
        if let Some(path) = std::env::var_os(CHILD) {
            ReportEntry {
                index: 0,
                done: Some(PathBuf::from(path)),
                owner_pid: std::process::id(),
            }
            .fail("pkg.test\0ignored", &["pkg.Other", "pkg.Rejected"], 2);
        }
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("blood-bir-report-failure-{pid}"));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("done");
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "test_report::tests::test_failure_exits_with_exact_c_diagnostic_and_no_marker",
            ])
            .env(CHILD, &path)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            output.stderr,
            b"blood failure: test pkg.test returned error pkg.Rejected (tag 2), propagated by '?' or 'fail'\n"
        );
        assert!(!path.exists());
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn malformed_invocations_exit_without_c_exit_callbacks() {
        const CHILD: &str = "BLOOD_BIR_REPORT_ARGUMENT_CHILD";
        unsafe extern "C" {
            fn atexit(f: extern "C" fn()) -> c_int;
        }
        extern "C" fn unexpected_callback() {
            // SAFETY: The reason is a static NUL-terminated C string.
            unsafe { dprintf(2, c"unexpected atexit callback\n".as_ptr()) };
        }
        if let Some(mode) = std::env::var_os(CHILD) {
            // SAFETY: The callback has C ABI, static code, and no captured state.
            assert_eq!(unsafe { atexit(unexpected_callback) }, 0);
            let args = [c"report".as_ptr(), c"+1".as_ptr()];
            let argc = if mode == "count" { 1 } else { 2 };
            let _ = begin(
                argc,
                args.as_ptr().expose_provenance() as u64,
                c"BLOOD_TEST_DONE",
            );
            // A normal process exit would run the unexpected callback.
            std::process::exit(2);
        }
        for (mode, diagnostic) in [
            ("count", "wrong CLI argument count"),
            ("scalar", "invalid CLI scalar literal"),
        ] {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "test_report::tests::malformed_invocations_exit_without_c_exit_callbacks",
                ])
                .env(CHILD, mode)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(2));
            assert_eq!(
                output.stderr,
                format!("blood argument error: {diagnostic}\n").as_bytes()
            );
        }
    }

    #[test]
    fn parse_native_report_scalars() {
        assert_eq!(scalar(b"0001"), Some(1));
        assert_eq!(scalar(b"18446744073709551615"), Some(u64::MAX));
        for input in [
            b"".as_slice(),
            b"+1",
            b"1x",
            b" 0",
            b"\xff",
            b"18446744073709551616",
        ] {
            assert_eq!(scalar(input), None);
        }
    }
}
