//! Translated from `std.io_tests.chunk_tape`.
use crate::io_tests::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/io_tests.blood
/// Appends `bytes` to the input a later read hands out.
#[cfg(test)]
pub fn feed(bytes: &[u8]) {
    match CHUNK_TAPE.active() {
        Some(layer) => layer.feed(bytes),
        None => CHUNK_TAPE.required("std.io_tests.ChunkTape").feed(bytes),
    }
}
/// Makes every later read hand out at most `n` bytes (`0` means `1`).
#[cfg(test)]
pub fn set_chunk(n: u64) {
    match CHUNK_TAPE.active() {
        Some(layer) => layer.set_chunk(n),
        None => CHUNK_TAPE.required("std.io_tests.ChunkTape").set_chunk(n),
    }
}
/// How many reads have happened.
#[cfg(test)]
pub fn reads() -> u64 {
    match CHUNK_TAPE.active() {
        Some(layer) => layer.reads(),
        None => CHUNK_TAPE.required("std.io_tests.ChunkTape").reads(),
    }
}
/// How many seeded bytes are still to be read.
#[cfg(test)]
pub fn left() -> u64 {
    match CHUNK_TAPE.active() {
        Some(layer) => layer.left(),
        None => CHUNK_TAPE.required("std.io_tests.ChunkTape").left(),
    }
}
/// Hands the next chunk to `into`: how many bytes landed, `0` at the end of input.
#[cfg(test)]
pub fn next(into: &mut Bytes) -> u64 {
    match CHUNK_TAPE.active() {
        Some(layer) => layer.next(into),
        None => CHUNK_TAPE.required("std.io_tests.ChunkTape").next(into),
    }
}
