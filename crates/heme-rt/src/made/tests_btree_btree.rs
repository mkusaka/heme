//! Translated from `std.tests.btree_btree`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/btree/btree_tests.blood
#[cfg(test)]
impl PartialOrd for BTreeTaggedKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for BTreeTaggedKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

// std/btree/btree_tests.blood
#[cfg(test)]
impl PartialOrd for BTreeUnitKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for BTreeUnitKey {
    fn cmp(&self, other: &Self) -> Ordering {
        Ordering::Equal
    }
}

// std/btree/btree_tests.blood
#[cfg(test)]
impl PartialEq for BTreeOwnedKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
#[cfg(test)]
impl Eq for BTreeOwnedKey {}

// std/btree/btree_tests.blood
#[cfg(test)]
impl PartialOrd for BTreeOwnedKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for BTreeOwnedKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}
