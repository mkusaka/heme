//! Translated from `std.mem_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const BYTE_ALIGN: u64 = std::mem::align_of::<u8>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const BYTE_SIZE: u64 = std::mem::size_of::<u8>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn generic_align<T>() -> u64 {
    std::mem::align_of::<T>() as u64
}

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn generic_size<T>() -> u64 {
    std::mem::size_of::<T>() as u64
}

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const FLOAT_ALIGN: u64 = std::mem::align_of::<f32>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const FLOAT_SIZE: u64 = std::mem::size_of::<f32>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const WORD_ALIGN: u64 = std::mem::align_of::<u64>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const WORD_SIZE: u64 = std::mem::size_of::<u64>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const NOPAD_ALIGN: u64 = std::mem::align_of::<NoPad>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const NOPAD_SIZE: u64 = std::mem::size_of::<NoPad>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const ALIGNED_ALIGN: u64 = std::mem::align_of::<Aligned>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const ALIGNED_SIZE: u64 = std::mem::size_of::<Aligned>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const WRAPPED_ALIGN: u64 = std::mem::align_of::<Wrapped>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const WRAPPED_SIZE: u64 = std::mem::size_of::<Wrapped>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const TAG_ALIGN: u64 = std::mem::align_of::<rt::mem_tests::Tag>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const TAG_SIZE: u64 = std::mem::size_of::<rt::mem_tests::Tag>() as u64;

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn tracks() -> Vec<Track> {
    let mut ts: Vec<Track> = Vec::new();
    ts.push(Track {
        name: Str::lit("a"),
        notes: vec![Str::lit("x"), Str::lit("y")],
    });
    ts.push(Track {
        name: Str::lit("b"),
        notes: vec![Str::lit("z")],
    });
    ts
}

// std/mem_tests.blood
#[cfg(test)]
/// Moves every track's notes out, emptying each track in place.
#[cfg(test)]
pub fn drain_notes(ts: &mut Vec<Track>) -> Vec<Vec<Str>> {
    let mut all: Vec<Vec<Str>> = Vec::new();
    for i in 0u64..ts.len() as u64 {
        all.push(std::mem::take(&mut ts[i as usize].notes));
    }
    all
}

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn redeem(ticket: Ticket) -> u64 {
    let Ticket { id } = ticket;
    id
}

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn redeem_if_present(ticket: Option<Ticket>) -> u64 {
    match ticket {
        None => 0,
        Some(value) => rt::mem_tests::redeem(value),
    }
}

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn take_first(names: &mut [Str]) -> Str {
    std::mem::take(&mut names[0])
}

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn record_then_stop(slot: &mut Option<Vec<u64>>) -> Result<(), NotFound> {
    let Some(mut draws) = std::mem::take(slot) else {
        return Ok(());
    };
    let end_1__ = 'defer_1: {
        draws.push(2);
        let _ = match draws.get(draws.len()).copied().ok_or(NotFound {}) {
            Ok(v) => v,
            Err(e) => break 'defer_1 Err(e),
        };
        Ok(())
    };
    *slot = Some(rt::clone_vec(&draws));
    end_1__
}

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn wipe_slice_sub(sl: &mut [u64]) {
    rt::volatile_zero(&mut sl[2..2]);
    rt::volatile_zero(&mut sl[1..4]);
}

// std/mem_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn wipe_zero_alloc_generic<T: Zeroable + Copy>(xs: &mut [T]) {
    let _budget = AllocBudget::new(0);
    rt::volatile_zero(xs);
}

// std/mem_tests.blood
#[derive(Clone, Copy, Debug)]
#[repr(u32)]
#[cfg(test)]
pub enum Tag {
    A,
    B,
}
