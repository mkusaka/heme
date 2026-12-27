//! Translated from `std.sys.ColorMode`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/color.blood
impl ColorMode {
    /// Whether ANSI color output should be emitted on `fd` (`1` for stdout, `2` for stderr):
    /// - Explicit `ColorMode.Never` -> `false`.
    /// - Explicit `ColorMode.Always` -> `true`, except on a Windows console that refuses
    ///   `ENABLE_VIRTUAL_TERMINAL_PROCESSING` (pipes and files still return `true`).
    /// - `ColorMode.Auto`:
    ///   1. Non-empty `NO_COLOR` disables color (no-color.org).
    ///   2. Non-empty, non-`"0"` `FORCE_COLOR` or `CLICOLOR_FORCE` enables color, still returning
    ///      `false` on a Windows console that refuses `ENABLE_VIRTUAL_TERMINAL_PROCESSING` so legacy
    ///      consoles never receive raw escapes.
    ///   3. `CLICOLOR=0` or `TERM=dumb` disables color.
    ///   4. Otherwise requires `Stdio.is_tty(fd)`, and on Windows idempotently enables virtual
    ///      terminal processing on real consoles.
    pub fn is_enabled(self, fd: i32) -> bool {
        match self {
            ColorMode::Never => false,
            ColorMode::Always => rt::sys::enable_vt_if_console(fd),
            ColorMode::Auto => {
                if rt::no_color(&rt::sys::env::var("NO_COLOR")) {
                    return false;
                }
                if rt::force_color(&rt::sys::env::var("FORCE_COLOR"))
                    || rt::force_color(&rt::sys::env::var("CLICOLOR_FORCE"))
                {
                    return rt::sys::enable_vt_if_console(fd);
                }
                if rt::sys::env::var("CLICOLOR").unwrap_or_default() == "0" {
                    return false;
                }
                if rt::sys::env::var("TERM").unwrap_or_default() == "dumb" {
                    return false;
                }
                if !rt::sys::stdio::is_tty(fd) {
                    return false;
                }
                rt::sys::enable_vt_if_console(fd)
            }
        }
    }
}

// std/sys/color.blood
impl ColorMode {
    /// Parses exactly `"never"`, `"always"` or `"auto"`, failing `std.Malformed { at: 0 }`
    /// otherwise.
    pub fn parse(text: &str) -> Result<ColorMode, Malformed> {
        if text == "never" {
            Ok(ColorMode::Never)
        } else if text == "always" {
            Ok(ColorMode::Always)
        } else if text == "auto" {
            Ok(ColorMode::Auto)
        } else {
            Err(Malformed { at: 0 })
        }
    }
}
