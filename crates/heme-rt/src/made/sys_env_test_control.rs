//! Translated from `std.sys.env.test_control`.
pub use crate::made::types::*;
use crate::sys::env::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/layers.blood
/// Sets `name` to `value`, replacing any earlier value (invalid names or NUL values are ignored).
pub fn set(name: &str, value: &str) {
    match TEST_CONTROL.active() {
        Some(layer) => layer.set(name, value),
        None => TEST_CONTROL
            .required("std.sys.Env.TestControl")
            .set(name, value),
    }
}
/// Sets `name` to raw OS bytes `value`, failing `std.Malformed` on an invalid name or NUL byte.
pub fn set_bytes(name: &str, value: &[u8]) -> Result<(), Malformed> {
    match TEST_CONTROL.active() {
        Some(layer) => layer.set_bytes(name, value),
        None => TEST_CONTROL
            .required("std.sys.Env.TestControl")
            .set_bytes(name, value),
    }
}
/// Removes `name`, as if it were never set.
pub fn unset(name: &str) {
    match TEST_CONTROL.active() {
        Some(layer) => layer.unset(name),
        None => TEST_CONTROL.required("std.sys.Env.TestControl").unset(name),
    }
}
/// Appends `a` as the next command-line argument.
pub fn push_arg(a: &str) {
    match TEST_CONTROL.active() {
        Some(layer) => layer.push_arg(a),
        None => TEST_CONTROL.required("std.sys.Env.TestControl").push_arg(a),
    }
}
/// Appends raw OS bytes `a` as the next command-line argument (lossless in `arg_bytes`,
/// lossy `U+FFFD` in `arg`, matching `SystemEnv`).
pub fn push_arg_bytes(a: &[u8]) {
    match TEST_CONTROL.active() {
        Some(layer) => layer.push_arg_bytes(a),
        None => TEST_CONTROL
            .required("std.sys.Env.TestControl")
            .push_arg_bytes(a),
    }
}
/// Removes every command-line argument.
pub fn clear_args() {
    match TEST_CONTROL.active() {
        Some(layer) => layer.clear_args(),
        None => TEST_CONTROL
            .required("std.sys.Env.TestControl")
            .clear_args(),
    }
}
/// Sets the name `hostname` answers.
pub fn set_hostname(h: &str) {
    match TEST_CONTROL.active() {
        Some(layer) => layer.set_hostname(h),
        None => TEST_CONTROL
            .required("std.sys.Env.TestControl")
            .set_hostname(h),
    }
}
/// How many variables are set.
pub fn var_count() -> u64 {
    match TEST_CONTROL.active() {
        Some(layer) => layer.var_count(),
        None => TEST_CONTROL.required("std.sys.Env.TestControl").var_count(),
    }
}
