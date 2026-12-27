//! Translated from `std.tests.bind_pack`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bind/pack_tests.blood
#[cfg(test)]
impl PartialEq for LooseKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
#[cfg(test)]
impl Eq for LooseKey {}

// std/bind/pack_tests.blood
#[cfg(test)]
impl PartialOrd for LooseKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for LooseKey {
    fn cmp(&self, other: &Self) -> Ordering {
        Ordering::Less
    }
}

// std/bind/pack_tests.blood
#[cfg(test)]
impl rt::Hash for LooseKey {
    fn hash(&self) -> u64 {
        self.id
    }
}
