//! Process boundary for the native test runner's single-dispatch protocol.

use crate::{P, Slice};
use core::ffi::{CStr, c_char, c_int};
use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::IntoRawFd;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

unsafe extern "C" {
    fn unsetenv(name: *const c_char) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn dprintf(fd: c_int, format: *const c_char, ...) -> c_int;
    fn _exit(status: c_int) -> !;
}

struct ReportMarker {
    path: PathBuf,
    owner_pid: u32,
}

struct SkipFormat {
    magic: &'static [u8; 16],
    max_reason: usize,
    status: u8,
}

static REPORT_MARKER: OnceLock<ReportMarker> = OnceLock::new();
static SKIP_FORMAT: OnceLock<SkipFormat> = OnceLock::new();
static SKIP_ARMED: AtomicBool = AtomicBool::new(false);
static INVOCATION_ORDINAL: AtomicU64 = AtomicU64::new(0);

pub struct ReportEntry<'a> {
    pub index: u64,
    marker: Option<&'a ReportMarker>,
}

impl ReportMarker {
    fn write(&self, parts: &[&[u8]]) -> bool {
        self.owner_pid == std::process::id() && write_marker(&self.path, parts).is_ok()
    }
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

fn dispatch_index(bytes: &[u8], cases: &[(u64, u64)]) -> Option<u64> {
    let Some(separator) = bytes.iter().position(|&byte| byte == b':') else {
        return scalar(bytes);
    };
    let id = (
        scalar(&bytes[..separator])?,
        scalar(&bytes[separator + 1..])?,
    );
    cases
        .iter()
        .position(|&candidate| candidate == id)
        .map(|index| index as u64)
}

/// Read a single-dispatch invocation from the native runner's numeric slot ABI.
pub fn begin(argc: u64, argv: u64, done_env: &'static CStr) -> Result<ReportEntry<'static>, c_int> {
    begin_selected(argc, argv, done_env, &[])
}

/// Read a numeric slot or an authenticated test ID in checked dispatch order.
pub fn begin_selected(
    argc: u64,
    argv: u64,
    done_env: &'static CStr,
    cases: &[(u64, u64)],
) -> Result<ReportEntry<'static>, c_int> {
    if argc != 2 {
        argument_error(c"wrong CLI argument count");
    }
    let args = P::<*const c_char>::from_address(argv);
    let arg = args.element(1).read();
    // SAFETY: The C test entry supplies argc argument pointers, each pointing
    // to a live NUL-terminated string for the duration of startup.
    let param = unsafe { CStr::from_ptr(arg) };
    let Some(index) = dispatch_index(param.to_bytes(), cases) else {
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
    let marker = if let Some(path) = raw_done
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
    {
        REPORT_MARKER
            .set(ReportMarker {
                path,
                owner_pid: std::process::id(),
            })
            .map_err(|_| 2)?;
        REPORT_MARKER.get()
    } else {
        None
    };
    Ok(ReportEntry { index, marker })
}

/// After the check has flushed C stdio, attempt the native out-of-band skip record.
/// Return without changing control flow when no trusted marker can be written.
pub fn try_skip(reason: Slice<u8>) {
    if reason.len == 0 || reason.data.as_raw().is_null() || !SKIP_ARMED.load(Ordering::Acquire) {
        return;
    }
    let (Some(marker), Some(format)) = (REPORT_MARKER.get(), SKIP_FORMAT.get()) else {
        return;
    };
    if marker.owner_pid != std::process::id() {
        return;
    }
    let count = reason.len.min(format.max_reason as u64) as usize;
    // SAFETY: The checked full text comparison lends the live bytes for this call.
    // The length is capped before forming a shared reference into that extent.
    let bytes = unsafe { std::slice::from_raw_parts(reason.data.as_raw(), count) };
    let ordinal = INVOCATION_ORDINAL.load(Ordering::Acquire).to_le_bytes();
    let length = reason.len.to_le_bytes();
    if marker.write(&[format.magic, &ordinal, &length, bytes]) {
        // SAFETY: The original test process committed and closed the native skip
        // record. Early skip never runs the normal cleanup or C exit callbacks.
        unsafe { _exit(c_int::from(format.status)) }
    }
}

/// Called after the logical report dispatcher and normal native cleanup return.
/// A failed/aborted test, a fork child, or an existing file cannot claim success.
impl ReportEntry<'_> {
    /// Install the pinned native skip format before calling the checked test dispatch.
    pub fn enable_skip(&self, magic: &'static [u8; 16], max_reason: usize, status: u8) {
        if self.marker.is_some()
            && max_reason != 0
            && max_reason <= isize::MAX as usize
            && SKIP_FORMAT
                .set(SkipFormat {
                    magic,
                    max_reason,
                    status,
                })
                .is_ok()
        {
            SKIP_ARMED.store(true, Ordering::Release);
        }
    }

    /// Publish the zero-based invocation ordinal before entering a checked test.
    /// The Skip hook also runs on test worker threads and uses the same ordinal.
    pub fn invoke<T>(&self, ordinal: u64, dispatch: impl FnOnce() -> T) -> T {
        if self.marker.is_some() {
            INVOCATION_ORDINAL.store(ordinal, Ordering::Release);
        }
        dispatch()
    }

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
        if let Some(marker) = self.marker {
            SKIP_ARMED.store(false, Ordering::Release);
            if status == 0 {
                let _ = marker.write(&[magic]);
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

fn write_marker(path: &Path, parts: &[&[u8]]) -> std::io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    for part in parts {
        file.write_all(part)?;
    }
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
        let own = ReportMarker {
            path: path.clone(),
            owner_pid: pid,
        };
        let foreign = ReportMarker {
            path: path.clone(),
            owner_pid: pid.wrapping_add(1),
        };
        let report = || ReportEntry {
            index: 0,
            marker: Some(&own),
        };
        assert_eq!(report().finish(7, b"BLOOD_TEST_DONE1"), 1);
        assert_eq!(report().finish(256, b"BLOOD_TEST_DONE1"), 1);
        assert_eq!(
            ReportEntry {
                index: 0,
                marker: Some(&foreign)
            }
            .finish(0, b"BLOOD_TEST_DONE1"),
            0
        );
        assert!(!path.exists());
        assert_eq!(report().finish(0, b"BLOOD_TEST_DONE1"), 0);
        assert_eq!(std::fs::read(&path).unwrap(), b"BLOOD_TEST_DONE1");
        assert_eq!(report().finish(0, b"replacement"), 0);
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
            let marker = ReportMarker {
                path: PathBuf::from(path),
                owner_pid: std::process::id(),
            };
            ReportEntry {
                index: 0,
                marker: Some(&marker),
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
    fn single_dispatch_skip_records_raw_reason_and_invocation_ordinal() {
        use std::os::unix::process::ExitStatusExt;
        unsafe extern "C" {
            fn fork() -> c_int;
            fn waitpid(pid: c_int, status: *mut c_int, flags: c_int) -> c_int;
        }

        const CHILD: &str = "BLOOD_BIR_REPORT_SKIP_CHILD";
        const KEY: &str = "BLOOD_TEST_DONE";
        if let Some(mode) = std::env::var_os(CHILD) {
            let args = [c"report".as_ptr(), c"7".as_ptr()];
            let report = begin(
                2,
                args.as_ptr().expose_provenance() as u64,
                c"BLOOD_TEST_DONE",
            )
            .unwrap();
            assert_eq!(report.index, 7);
            assert!(std::env::var_os(KEY).is_none());
            if mode != "unarmed" {
                report.enable_skip(b"BLOOD_TEST_SKIP1", 3, 77);
            }
            let reason: &[u8] = if mode == "empty" { b"" } else { b"a\0\xffxy" };
            let reason = Slice {
                data: P::from_raw(reason.as_ptr().cast_mut()),
                len: reason.len() as u64,
            };
            if mode == "later" {
                report.invoke(0, || {});
                report.invoke(2, || try_skip(reason));
                std::process::exit(1);
            }
            if mode == "disarmed" {
                assert_eq!(report.finish(1, b"BLOOD_TEST_DONE1"), 1);
            }
            if mode == "forked" {
                // SAFETY: The child calls only the already-armed hook, which checks
                // its PID before touching the filesystem or reason, and then _exit.
                let pid = unsafe { fork() };
                if pid == 0 {
                    try_skip(reason);
                    // SAFETY: Terminate without running any inherited exit handlers.
                    unsafe { _exit(1) }
                }
                assert!(pid > 0);
                let mut status = 0;
                loop {
                    // SAFETY: pid is the live child from fork; status is writable.
                    if unsafe { waitpid(pid, &mut status, 0) } == pid {
                        break;
                    }
                    assert_eq!(
                        std::io::Error::last_os_error().kind(),
                        std::io::ErrorKind::Interrupted
                    );
                }
                assert_eq!(std::process::ExitStatus::from_raw(status).code(), Some(1));
            } else {
                try_skip(reason);
            }
            std::process::exit(1);
        }
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("blood-bir-report-skip-{pid}"));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("done");
        let run = |mode: &str, sentinel: &Path| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "test_report::tests::single_dispatch_skip_records_raw_reason_and_invocation_ordinal",
                ])
                .current_dir(&dir)
                .env(CHILD, mode)
                .env(KEY, sentinel)
                .output()
                .unwrap()
        };
        for (mode, sentinel) in [
            ("empty", path.as_path()),
            ("unarmed", path.as_path()),
            ("disarmed", path.as_path()),
            ("forked", path.as_path()),
            ("valid", Path::new("done")),
        ] {
            let output = run(mode, sentinel);
            assert_eq!(output.status.code(), Some(1));
            assert!(output.stderr.is_empty());
            assert!(!path.exists());
        }
        std::fs::write(&path, b"existing").unwrap();
        assert_eq!(run("valid", &path).status.code(), Some(1));
        assert_eq!(std::fs::read(&path).unwrap(), b"existing");
        std::fs::remove_file(&path).unwrap();
        for (mode, ordinal) in [("valid", 0u64), ("later", 2u64)] {
            let output = run(mode, &path);
            assert_eq!(output.status.code(), Some(77));
            assert!(output.stderr.is_empty());
            let mut expected = b"BLOOD_TEST_SKIP1".to_vec();
            expected.extend_from_slice(&ordinal.to_le_bytes());
            expected.extend_from_slice(&5u64.to_le_bytes());
            expected.extend_from_slice(b"a\0\xff");
            assert_eq!(std::fs::read(&path).unwrap(), expected);
            std::fs::remove_file(&path).unwrap();
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn resolve_only_ids_in_the_checked_dispatch_table() {
        let cases = [(7, 341), (7, 410), (14, 341)];
        assert_eq!(dispatch_index(b"7:410", &cases), Some(1));
        assert_eq!(dispatch_index(b"14:341", &cases), Some(2));
        assert_eq!(dispatch_index(b"2", &cases), Some(2));
        for bad in [
            b"7:411".as_slice(),
            b"7:410:0",
            b"0:341",
            b":341",
            b"7:",
            b"+7:410",
        ] {
            assert_eq!(dispatch_index(bad, &cases), None);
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
