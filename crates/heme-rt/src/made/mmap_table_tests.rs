//! Translated from `std.mmap_table_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/mem/mmap_table_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn advise_all(m: &ReadMap) -> Result<(), Errno> {
    m.advise(MmapAdvice::Normal)?;
    m.advise(MmapAdvice::Random)?;
    m.advise(MmapAdvice::Sequential)?;
    m.advise(MmapAdvice::WillNeed)?;
    m.advise(MmapAdvice::DontNeed)
}
