//! Machine-data operations for checked, generated Blood programs.
//!
//! This is an internal backend boundary, not a safe general-purpose memory API.
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(not(target_pointer_width = "64"))]
compile_error!("the BIR runtime uses Blood's 64-bit native layouts");

mod aggregate;
pub mod atomic;
pub mod ffi;
#[path = "../headers.rs"]
mod headers;
pub mod memory;
pub mod park;
#[path = "../places.rs"]
mod places;
#[path = "../sequences.rs"]
mod sequences;
mod static_data;
pub mod thread;
pub mod volatile;

pub use aggregate::{read_field, write_field};
pub use headers::{Buf, Str};
pub use places::{P, Slot};
pub use sequences::Slice;
pub use static_data::{StaticAddr, read_baked};
