//! `pkg/tui/id.blood`.
use crate::*;

/// Order-sensitive hierarchical identity (`Id { bits: 0 }` is the unkeyed sentinel `NO_ID`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Id {
pub bits: u64,
}
rt::shown_piece!(Id);
impl std::fmt::Display for Id {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Id {{ bits: {} }}", self.bits)
}
}
impl rt::Hash for Id {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.bits)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Unkeyed sentinel identity (`Id { bits: 0 }`).
pub const NO_ID: Id = Id { bits: 0 };

/// Root basis for hierarchical component keys.
pub const ROOT_ID: Id = Id { bits: 0x9e37_79b9_7f4a_7c15 };

impl Id {
/// Returns the root identity (`ROOT_ID`).
#[inline]
pub fn root() -> Id {
ROOT_ID
}
}

impl Id {
/// Returns the unkeyed sentinel identity (`NO_ID`).
#[inline]
pub fn none() -> Id {
NO_ID
}
}

impl Id {
/// Whether `k` is the unkeyed sentinel identity.
#[inline]
pub fn is_none(self) -> bool {
self.bits == 0
}
}

impl Id {
/// Derives a named child key under `parent`.
#[inline]
pub fn child(self, name: &str) -> Id {
Id { bits: id_step(self.bits, id_mix(1, rt::Hash::hash(name))) }
}
}

impl Id {
/// Derives an indexed child key under `parent` (distinct domain from `Id.child`).
#[inline]
pub fn index(self, at: u64) -> Id {
Id { bits: id_step(self.bits, id_mix(2, at)) }
}
}

/// Derives an ordinal auto-identity under `parent` in domain tag 3 (distinct domain from `Id.child`
/// tag 1 and `Id.index` tag 2; 64-bit hash, not collision-free) for unkeyed containers that opt
/// into focus or `hover_background`.
#[inline]
pub(crate) fn auto_id(parent: Id, ordinal: u64) -> Id {
Id { bits: id_step(parent.bits, id_mix(3, ordinal)) }
}
