//! Implementation boundary for generated Blood machine semantics, not a sound safe Rust API.

mod places;
mod sequences;
pub use places::{P, Slot};
pub use sequences::Slice;
