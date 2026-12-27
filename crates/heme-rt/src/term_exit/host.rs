//! Translated from `std/rt/term_exit/host.blood`.
use super::*;

pub mod term_exit_bridge {
    use super::*;
}

pub mod term_wait_bridge {
    use super::*;
}

/// Unpacks the 8-byte POSIX `struct winsize` (`ws_row`, `ws_col`, `ws_xpixel`, `ws_ypixel`) from
/// the start of `val`.
#[inline]
pub fn th_unpack_winsize(val: SockValue) -> Winsize {
    let cells: u32 = SockValue::load_u32_le(val, 0);
    let pixels: u32 = SockValue::load_u32_le(val, 4);
    Winsize {
        rows: (cells & 65535) as u16,
        cols: (cells >> 16u32) as u16,
        x_pixels: (pixels & 65535) as u16,
        y_pixels: (pixels >> 16u32) as u16,
    }
}

/// Queries `fd` for visible character-cell (and POSIX pixel) dimensions: `TIOCGWINSZ` (retrying
/// `EINTR`) on POSIX, and `GetConsoleScreenBufferInfo` (`srWindow`; `CONOUT$` for validated
/// console input handles, zero pixels) on Windows. Fails `std.os.Errno` (`ENOSYS` on Wasm; on
/// Windows, `EBADF`, `EACCES` for console handles without read access, `ENOTTY`, or `EIO` for
/// negative or inverted `srWindow` coordinates; on POSIX, the underlying `errno`).
pub fn term_winsize(fd: i32) -> Result<Winsize, Errno> {
    if matches!(target_os(), Os::Windows) {
        return win_tty_winsize(fd);
    }
    if target_os() as u8 >= 2 {
        return Err(Errno { code: libc::ENOSYS });
    }
    let mut val: SockValue = SockValue { bytes: [0u8; 128] };
    Ok(loop {
        let got: Attempt<Winsize> = match 'try_2: {
            let _ = match sys::libc_ioctl(fd, TIOCGWINSZ, &mut val) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Attempt::Done(th_unpack_winsize(val)))
        } {
            Ok(v) => v,
            Err(Errno { code }) => interrupted(code),
        };
        if let Some(ws) = settle(got)? {
            break ws;
        } else {
            continue;
        }
    })
}
