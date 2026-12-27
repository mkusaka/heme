//! Translated from `std.sys.env.Test`.
pub use crate::made::types::*;
use crate::sys::env::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/layers.blood
impl Test {
    /// Removes every command-line argument on the active `std.sys.Env.Test`.
    #[inline]
    pub fn clear_args() {
        rt::sys::env::test_control::clear_args();
    }
}

// std/test/layers.blood
impl Test {
    /// Appends `a` as the next command-line argument on the active `std.sys.Env.Test`.
    #[inline]
    pub fn push_arg(a: &str) {
        rt::sys::env::test_control::push_arg(a);
    }
}

// std/test/layers.blood
impl Test {
    /// Appends raw OS bytes `a` as the next command-line argument on the active `std.sys.Env.Test`.
    #[inline]
    pub fn push_arg_bytes(a: &[u8]) {
        rt::sys::env::test_control::push_arg_bytes(a);
    }
}

// std/test/layers.blood
impl Test {
    /// Sets `name` to `value` on the active `std.sys.Env.Test`, replacing any earlier value. Invalid
    /// names (empty, `=`, NUL) or values containing NUL are ignored without modifying existing entries;
    /// use [[std.sys.Env.Test.set_bytes]] to receive `std.Malformed`.
    #[inline]
    pub fn set(name: &str, value: &str) {
        rt::sys::env::test_control::set(name, value);
    }
}

// std/test/layers.blood
impl Test {
    /// Sets `name` to raw OS bytes `value` on the active `std.sys.Env.Test`, failing
    /// `std.Malformed` when `name` is invalid (empty, `=`, NUL) or `value` holds a NUL byte.
    #[inline]
    pub fn set_bytes(name: &str, value: &[u8]) -> Result<(), Malformed> {
        rt::sys::env::test_control::set_bytes(name, value)
    }
}

// std/test/layers.blood
impl Test {
    /// Sets the host name answered by the active `std.sys.Env.Test`.
    #[inline]
    pub fn set_hostname(h: &str) {
        rt::sys::env::test_control::set_hostname(h);
    }
}

// std/test/layers.blood
impl Test {
    /// Removes `name` from the active `std.sys.Env.Test`, as if it were never set.
    #[inline]
    pub fn unset(name: &str) {
        rt::sys::env::test_control::unset(name);
    }
}

// std/test/layers.blood
impl Test {
    /// Returns how many environment variables are set on the active `std.sys.Env.Test`.
    #[inline]
    pub fn var_count() -> u64 {
        rt::sys::env::test_control::var_count()
    }
}
