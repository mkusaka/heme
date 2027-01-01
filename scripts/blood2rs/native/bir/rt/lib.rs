//! Implementation boundary for generated Blood machine semantics, not a sound safe Rust API.

#[cfg(not(target_pointer_width = "64"))]
compile_error!("the BIR runtime uses Blood's 64-bit native layouts");

mod headers;
mod places;
mod sequences;
pub use headers::{Buf, Str};
pub use places::{P, Slot};
pub use sequences::Slice;
