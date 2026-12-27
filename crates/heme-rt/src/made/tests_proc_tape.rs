//! Translated from `std.tests.proc_tape`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/host_helpers_tests.blood
#[cfg(test)]
pub fn set_reply(code: u8, stderr: &str) {
    match PROC_TAPE.active() {
        Some(layer) => layer.set_reply(code, stderr),
        None => PROC_TAPE.required("ProcTape").set_reply(code, stderr),
    }
}
#[cfg(test)]
pub fn last_program() -> Str {
    match PROC_TAPE.active() {
        Some(layer) => layer.last_program(),
        None => PROC_TAPE.required("ProcTape").last_program(),
    }
}
#[cfg(test)]
pub fn last_args() -> Vec<Str> {
    match PROC_TAPE.active() {
        Some(layer) => layer.last_args(),
        None => PROC_TAPE.required("ProcTape").last_args(),
    }
}
#[cfg(test)]
pub fn last_raw_win() -> Option<Str> {
    match PROC_TAPE.active() {
        Some(layer) => layer.last_raw_win(),
        None => PROC_TAPE.required("ProcTape").last_raw_win(),
    }
}
#[cfg(test)]
pub fn calls() -> u64 {
    match PROC_TAPE.active() {
        Some(layer) => layer.calls(),
        None => PROC_TAPE.required("ProcTape").calls(),
    }
}
#[cfg(test)]
pub fn record(cmd: &Command) -> Output {
    match PROC_TAPE.active() {
        Some(layer) => layer.record(cmd),
        None => PROC_TAPE.required("ProcTape").record(cmd),
    }
}
