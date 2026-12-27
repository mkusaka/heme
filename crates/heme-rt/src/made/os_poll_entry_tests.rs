//! Translated from `std.os.poll_entry_tests`.
pub use crate::made::types::*;
use crate::os::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/poll_entry_tests.blood
#[cfg(test)]
/// A `UtsName` whose `machine` field, where the running kernel keeps it, holds `machine`'s
/// bytes: what `uname(2)` writes there, without a system call.
#[cfg(test)]
pub(crate) fn machine_name(machine: &str) -> UtsName {
    let at: u64 = if cfg!(target_os = "linux") { 260 } else { 1024 };
    let mut name: UtsName = UtsName { bytes: [0u8; 1536] };
    for i in 0..machine.len() as u64 {
        name.bytes[(at + i) as usize] = machine.as_bytes()[i as usize];
    }
    name
}
