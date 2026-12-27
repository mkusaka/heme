//! Translated from `std.result_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/result_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_payload(code: u64, suffix: &str) -> rt::result_tests::Payload {
    rt::result_tests::Payload {
        code,
        text: rt::str_concat("payload-beyond-inline-capacity-", suffix),
        items: vec![code, code + 1],
    }
}

// std/result_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn shelf_bytes(s: &Shelf, i: u64) -> Result<&[u8], ShelfFault> {
    if i != 0 {
        return Err(ShelfFault::Usage);
    }
    Ok(&s.bytes)
}

// std/result_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn shelf_cell(s: &Shelf, i: u64) -> Result<&ShelfCell, ShelfFault> {
    if i >= s.cells.len() as u64 {
        return Err(ShelfFault::Usage);
    }
    Ok(&s.cells[i as usize])
}

// std/result_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn shelf_label(s: &Shelf, i: u64) -> Result<&str, ShelfFault> {
    if i != 0 {
        return Err(ShelfFault::Corrupt);
    }
    Ok(&s.label)
}

// std/result_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn shelf_row(s: &Shelf, i: u64) -> Result<&rt::result_tests::Payload, ShelfFault> {
    if i >= s.rows.len() as u64 {
        return Err(ShelfFault::Usage);
    }
    Ok(&s.rows[i as usize])
}

// std/result_tests.blood
#[cfg(test)]
/// The failure lane of a borrowed result, tested without taking the view.
#[cfg(test)]
pub(crate) fn shelf_row_refused(s: &Shelf, i: u64) -> bool {
    let r = rt::result_tests::shelf_row(s, i);
    matches!(r, Err(ShelfFault::Usage))
}

// std/result_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct Payload {
    pub code: u64,
    pub text: Str,
    pub items: Vec<u64>,
}
