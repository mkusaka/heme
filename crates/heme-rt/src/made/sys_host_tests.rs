//! Translated from `std.sys_host_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[cfg(test)]
/// Opens `path` and relies on `defer std.sys.close_quiet(move fd)` on both normal and error exits.
#[cfg(test)]
pub(crate) fn defer_close_probe(
    path: &str,
    fail_after: bool,
    seen_raw: &mut i32,
) -> Result<(), IoError> {
    let fd: Fd = rt::sys::fs::open(path, OpenHow::Read)?;
    *seen_raw = fd.raw;
    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
    if fail_after {
        return Err(rt::sys::io(IoKind::Denied, "boom"));
    };
    Ok(())
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_prompt_err(
    input: &[u8],
    prompt: &str,
    max_bytes: u64,
    want_kind: IoKind,
) -> Result<bool, Malformed> {
    {
        let _layer_2 = rt::sys::stdio::Capture::provide();
        let _layer_3 = rt::MockTty::provide();

        rt::sys::stdio::Capture::feed(input);
        let got: Option<IoError> = match 'try_1: {
            let _ = match rt::sys::tty::prompt_no_echo(prompt, max_bytes) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(IoError { kind, path }) => Some(rt::sys::io(kind, &path)),
        };
        let kind_ok: bool =
            matches!(&got, Some(err) if err.kind == want_kind && err.path == "<stdin>");
        let snap: MockTtyState = rt::mock_tty_control::snapshot();
        let mode_ok: bool = snap.raw_calls == 1
            && snap.restore_calls == 1
            && rt::sys_host_tests::mock_tty_mode_eq(snap.saved_mode, snap.restored_mode);
        let err_ok: bool = rt::sys::stdio::Capture::stderr_text()? == rt::text(&[&prompt, &"\n"]);
        Ok(kind_ok && mode_ok && err_ok)
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
/// Runs `std.sys.Tty.prompt_no_echo` against `Stdio.Capture` + `MockTty` and returns whether
/// `raw_mode` and `restore` were each called once on fd `0` with the saved `TtyMode` restored.
#[cfg(test)]
pub(crate) fn check_prompt_ok(
    input: &[u8],
    prompt: &str,
    max_bytes: u64,
    want: &str,
) -> Result<bool, rt::OneOf2<IoError, Malformed>> {
    {
        let _layer_1 = rt::sys::stdio::Capture::provide();
        let _layer_2 = rt::MockTty::provide();

        rt::sys::stdio::Capture::feed(input);
        let got: Bytes = rt::sys::tty::prompt_no_echo(prompt, max_bytes).map_err(rt::OneOf2::A)?;
        let text_ok: bool = bytes_to_str(&got).map_err(rt::OneOf2::B)? == *want;
        let snap: MockTtyState = rt::mock_tty_control::snapshot();
        let mode_ok: bool = snap.raw_calls == 1
            && snap.restore_calls == 1
            && snap.last_raw_fd == 0
            && snap.last_restore_fd == 0
            && rt::sys_host_tests::mock_tty_mode_eq(snap.saved_mode, snap.restored_mode);
        let err_ok: bool = rt::sys::stdio::Capture::stderr_text().map_err(rt::OneOf2::B)?
            == rt::text(&[&prompt, &"\n"]);
        Ok(text_ok && mode_ok && err_ok)
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn mock_tty_zero_mode() -> TtyMode {
    TtyMode { words: [0u64; 9] }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn host_test_win_env_map() -> EnvMap {
    rt::EnvMap::from_in(EnvCase::Exact, &[(Str::lit("OS"), Str::lit("Windows_NT"))])
        .ok()
        .unwrap_or_else(|| rt::EnvMap::empty_in(EnvCase::Exact))
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn mock_tty_default_mode() -> TtyMode {
    TtyMode {
        words: [
            0x1122_3344_5566_7788,
            0xAABB_CCDD_EEFF_0011,
            0,
            0,
            0,
            0,
            0,
            0,
            9,
        ],
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn mock_tty_init_state() -> std::sync::Arc<rt::sync::Mutex<MockTtyState>> {
    std::sync::Arc::new(rt::sync::Mutex::new(MockTtyState {
        raw_calls: 0,
        restore_calls: 0,
        last_raw_fd: -1,
        last_restore_fd: -1,
        saved_mode: rt::sys_host_tests::mock_tty_default_mode(),
        restored_mode: rt::sys_host_tests::mock_tty_zero_mode(),
        fail_raw: None,
        fail_restore: None,
    }))
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn step_stdio_init() -> std::sync::Arc<rt::sync::Mutex<StepStdioState>> {
    std::sync::Arc::new(rt::sync::Mutex::new(StepStdioState {
        data: Bytes::new(),
        pos: 0,
        fail_code: None,
        fail_at: 0,
    }))
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn mock_tty_mode_eq(a: TtyMode, b: TtyMode) -> bool {
    for i in 0u64..9 {
        if a.words[i as usize] != b.words[i as usize] {
            return false;
        }
    }
    true
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn newline_fail_init() -> std::sync::Arc<rt::sync::Mutex<NewlineFailStdioState>> {
    std::sync::Arc::new(rt::sync::Mutex::new(NewlineFailStdioState {
        data: Bytes::new(),
        sent: false,
        err_writes: 0,
    }))
}
