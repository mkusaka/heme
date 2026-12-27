//! Translated from `std.sys.stdio.capture_control`.
pub use crate::made::types::*;
use crate::sys::stdio::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/layers.blood
/// Appends `bytes` to the input a later `read_in` hands out.
pub fn feed(bytes: &[u8]) {
    match CAPTURE_CONTROL.active() {
        Some(layer) => layer.feed(bytes),
        None => CAPTURE_CONTROL
            .required("std.sys.Stdio.CaptureControl")
            .feed(bytes),
    }
}
/// Appends `s`'s bytes to the input a later `read_in` hands out.
pub fn feed_text(s: &str) {
    match CAPTURE_CONTROL.active() {
        Some(layer) => layer.feed_text(s),
        None => CAPTURE_CONTROL
            .required("std.sys.Stdio.CaptureControl")
            .feed_text(s),
    }
}
/// Makes `is_tty` answer `on` for every descriptor.
pub fn set_tty(on: bool) {
    match CAPTURE_CONTROL.active() {
        Some(layer) => layer.set_tty(on),
        None => CAPTURE_CONTROL
            .required("std.sys.Stdio.CaptureControl")
            .set_tty(on),
    }
}
/// stdout's bytes so far, as a fresh independent list without draining.
pub fn stdout_bytes() -> Vec<u8> {
    match CAPTURE_CONTROL.active() {
        Some(layer) => layer.stdout_bytes(),
        None => CAPTURE_CONTROL
            .required("std.sys.Stdio.CaptureControl")
            .stdout_bytes(),
    }
}
/// stderr's bytes so far, as a fresh independent list without draining.
pub fn stderr_bytes() -> Vec<u8> {
    match CAPTURE_CONTROL.active() {
        Some(layer) => layer.stderr_bytes(),
        None => CAPTURE_CONTROL
            .required("std.sys.Stdio.CaptureControl")
            .stderr_bytes(),
    }
}
/// stdout's bytes as UTF-8 text without draining, or `Malformed` at the first invalid byte.
pub fn stdout_text() -> Result<Str, Malformed> {
    match CAPTURE_CONTROL.active() {
        Some(layer) => layer.stdout_text(),
        None => CAPTURE_CONTROL
            .required("std.sys.Stdio.CaptureControl")
            .stdout_text(),
    }
}
/// stderr's bytes as UTF-8 text without draining, or `Malformed` at the first invalid byte.
pub fn stderr_text() -> Result<Str, Malformed> {
    match CAPTURE_CONTROL.active() {
        Some(layer) => layer.stderr_text(),
        None => CAPTURE_CONTROL
            .required("std.sys.Stdio.CaptureControl")
            .stderr_text(),
    }
}
/// How many input bytes have not been read yet.
pub fn stdin_left() -> u64 {
    match CAPTURE_CONTROL.active() {
        Some(layer) => layer.stdin_left(),
        None => CAPTURE_CONTROL
            .required("std.sys.Stdio.CaptureControl")
            .stdin_left(),
    }
}
/// Forgets everything written to stdout, keeping the input and stderr.
pub fn clear_stdout() {
    match CAPTURE_CONTROL.active() {
        Some(layer) => layer.clear_stdout(),
        None => CAPTURE_CONTROL
            .required("std.sys.Stdio.CaptureControl")
            .clear_stdout(),
    }
}
/// Forgets everything written to stderr, keeping the input and stdout.
pub fn clear_stderr() {
    match CAPTURE_CONTROL.active() {
        Some(layer) => layer.clear_stderr(),
        None => CAPTURE_CONTROL
            .required("std.sys.Stdio.CaptureControl")
            .clear_stderr(),
    }
}
