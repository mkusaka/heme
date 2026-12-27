//! Translated from `std.sys.tty`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/host.blood
/// The machine's terminal: `ioctl` (`TIOCGWINSZ`, plus Linux `TCGETS`/`TCSETSF`) through
/// `std.os.Libc`, Darwin `termios` through `std.sys.TtySys` (each retrying `EINTR`), and Win32
/// `GetConsoleMode`/`SetConsoleMode`/`GetConsoleScreenBufferInfo` on Windows.
pub struct Live;
impl Live {
    pub fn provide() -> Option<rt::service::Provided> {
        TTY.active()?;
        Some(TTY.provide_fixed(&(&Self as &dyn Tty)))
    }
}
impl Tty for Live {
    fn winsize(&self, fd: Fd) -> Result<Winsize, IoError> {
        Ok(match rt::os::term_winsize(fd.raw) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
        })
    }
    fn raw_mode(&self, fd: Fd) -> Result<TtyMode, IoError> {
        if cfg!(target_os = "linux") {
            return rt::linux_tty_raw_mode(fd.raw);
        }
        if cfg!(target_os = "macos") {
            if {
                let _layer_1 = rt::sys::SystemEnv::provide();

                rt::sys::host_is_windows()
            } {
                return Err(rt::sys::io_of(libc::ENOSYS, ""));
            }
            if fd.raw < 0 {
                return Err(rt::sys::io_of(libc::EBADF, ""));
            }
            let mut was: TtyMode = TtyMode { words: [0u64; 9] };
            loop {
                let got: Attempt<()> = match 'try_3: {
                    {
                        let _ = match rt::raw::sys::tty_sys::tcgetattr(fd.raw, &mut was) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                    }
                    Ok(Attempt::Done(()))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted(code),
                };
                match got {
                    Attempt::Done(..) => break,
                    Attempt::Again => continue,
                    Attempt::Err(code) => return Err(rt::sys::io_of(code, "")),
                }
            }
            let mut raw: TtyMode = TtyMode { words: was.words };
            rt::raw::sys::tty_sys::cfmakeraw(&mut raw);
            rt::set_mode(fd.raw, raw)?;
            return Ok(was);
        }
        Err(rt::sys::io_of(libc::ENOSYS, ""))
    }
    fn restore(&self, fd: Fd, mode: TtyMode) -> Result<(), IoError> {
        if cfg!(target_os = "linux") {
            rt::linux_tty_restore(fd.raw, mode)?;
            return Ok(());
        }
        if cfg!(target_os = "macos") {
            if {
                let _layer_4 = rt::sys::SystemEnv::provide();

                rt::sys::host_is_windows()
            } {
                return Err(rt::sys::io_of(libc::ENOSYS, ""));
            }
            if fd.raw < 0 {
                return Err(rt::sys::io_of(libc::EBADF, ""));
            }
            rt::set_mode(fd.raw, mode)?;
            return Ok(());
        }
        Err(rt::sys::io_of(libc::ENOSYS, ""))
    }
}

// std/sys/host.blood
/// Switches standard input (descriptor `0`) into raw mode via `std.sys.Tty`, writes non-empty
/// `prompt` to standard error, and reads one unechoed line of at most `max_bytes` bytes (excluding
/// the terminating `\r`, `\n`, or `\r\n`). Keep `prompt` single-line (or use explicit `\r\n`), as
/// raw mode disables `OPOST` on POSIX.
///
/// Always restores the previous terminal mode before returning (including on error, EOF, Ctrl-C,
/// Ctrl-D, or over-length input) and writes a trailing `\n` to standard error only after cooked
/// mode is restored. Stderr writes go through [[std.sys.Stdio.write_err_bytes_no_sigpipe]] so
/// [[std.sys.SystemStdio]] prevents a closed stderr pipe from killing the process while stdin is
/// raw (blocking `SIGPIPE` on the calling thread on Linux, and acquiring the process-wide
/// refcounted `F_SETNOSIGPIPE` guard on fd `2` on macOS, assuming fd `2` is not concurrently
/// swapped via `dup2`), while non-system `Stdio` layers such as `Stdio.Capture` write directly
/// via `write_err_bytes` without touching descriptor `2` or the thread's signal mask. Fails with `raw_mode`'s error
/// (typically `ENOTTY`, leaving stderr untouched) when
/// stdin is not a terminal; `IoKind.Other { code: EINTR }` on Ctrl-C (`0x03`);
/// `IoKind.UnexpectedEof` on Ctrl-D (`0x04`) or EOF; and `IoKind.Invalid` if input exceeds
/// `max_bytes` (staying in raw mode to discard remaining bytes until `\r` or `\n` before restoring
/// so trailing characters are never echoed). Backspace (`0x7f`/`0x08`) deletes one UTF-8 scalar
/// value (no-op when empty or after overflow). Any input already buffered in the same read past the
/// first `\r` or `\n` is discarded; POSIX `TCSETSF`/`TCSAFLUSH` also flushes queued unread
/// type-ahead on `raw_mode` and `restore`, whereas Windows `SetConsoleMode` does not flush unread
/// console input (so a `\r\n` split across two reads on Windows may leave a leading `\n` for a
/// subsequent prompt). Scratch buffers, replaced growth buffers, erased bytes, and aborted results
/// are zeroized; the caller should zeroize the returned `Bytes` after use.
pub fn prompt_no_echo(prompt: &str, max_bytes: u64) -> Result<Bytes, IoError> {
    let stdin: Fd = rt::os::from_raw(0);
    rt::prompt_no_echo_on(stdin, prompt, max_bytes, "<stdin>")
}

// std/sys/host.blood
/// Returns the terminal's visible size in cells (and pixels when available; `0` on Windows).
/// Uses `TIOCGWINSZ` on POSIX and Win32 `GetConsoleScreenBufferInfo` (`srWindow`) on
/// Windows (console output handles are queried directly; validated console input handles
/// query `CONOUT$`; console handles without read access fail `IoKind.Denied`, translated from
/// `EACCES` by `io_of`); fails `Other` with `ENOSYS` on Wasm.
pub fn winsize(fd: Fd) -> Result<Winsize, IoError> {
    match TTY.active() {
        Some(layer) => layer.winsize(fd),
        None => Live.winsize(fd),
    }
}
/// Puts `fd` in raw mode: bytes arrive one at a time, unechoed and unedited. Uses
/// `TCGETS`/`TCSETSF` (`cfmakeraw` bits) on Linux, `cfmakeraw` + `tcsetattr(TCSAFLUSH)` on
/// macOS, and Win32 `GetConsoleMode`/`SetConsoleMode` on Windows (input console handles only;
/// console output handles fail `ENOTTY`, and write-only console handles without read access
/// fail `IoKind.Denied`, translated from `EACCES` via `win_tty_console_mode`), clearing
/// `ENABLE_PROCESSED_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT` and setting
/// `ENABLE_VIRTUAL_TERMINAL_INPUT` (retrying without `ENABLE_VIRTUAL_TERMINAL_INPUT` if
/// `SetConsoleMode` returns `ERROR_INVALID_PARAMETER` on a legacy console, and best-effort
/// restoring the prior mode on failure); fails `Other` with `ENOSYS` on Wasm. Returns the mode
/// it replaced, for `restore`.
pub fn raw_mode(fd: Fd) -> Result<TtyMode, IoError> {
    match TTY.active() {
        Some(layer) => layer.raw_mode(fd),
        None => Live.raw_mode(fd),
    }
}
/// Puts back a mode `raw_mode` returned. On Windows, write-only console handles without read
/// access fail `IoKind.Denied` (translated from `EACCES` via `win_tty_console_mode`).
pub fn restore(fd: Fd, mode: TtyMode) -> Result<(), IoError> {
    match TTY.active() {
        Some(layer) => layer.restore(fd, mode),
        None => Live.restore(fd, mode),
    }
}
