//! Translated from `std.derive_generic_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/derive_generic_tests.blood
/// The recursive shape `std.json.Value` has: an enum holding a `buf<Self>` field, which derives
/// once `buf<T>` has `Eq` (each item's own impl is the recursive step).
#[derive(Debug, PartialEq, Eq)]
#[cfg(test)]
pub enum Chain {
    End,
    More {
        next: Vec<rt::derive_generic_tests::Chain>,
        tag: Str,
    },
}
#[cfg(test)]
impl rt::deep::Deep for Chain {
    #[inline]
    fn has_children(&self) -> bool {
        match self {
            _ => false,
        }
    }
    fn unnest(&mut self, todo: &mut Option<Vec<Chain>>) {
        match self {
            _ => {}
        }
    }
}
#[cfg(test)]
impl Drop for Chain {
    #[inline]
    fn drop(&mut self) {
        if rt::deep::Deep::has_children(self) {
            rt::deep::free(self);
        }
    }
}
#[cfg(test)]
impl rt::deep::DeepCopy for Chain {
    fn bare(&self) -> Chain {
        match self {
            Chain::End => Chain::End,
            Chain::More { next: a0, tag: a1 } => Chain::More {
                next: a0.clone(),
                tag: a1.clone(),
            },
        }
    }
    fn copy_children<'a>(
        &'a self,
        to: &'a mut Chain,
        todo: &mut Option<Vec<rt::deep::Pair<'a, Chain>>>,
    ) {
        match (self, to) {
            _ => {}
        }
    }
}
#[cfg(test)]
impl Clone for Chain {
    #[inline]
    fn clone(&self) -> Chain {
        rt::deep::copy(self)
    }
}
