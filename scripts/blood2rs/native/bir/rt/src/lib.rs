//! Machine-data operations for checked, generated Blood programs.
//!
//! This is an internal backend boundary, not a safe general-purpose memory API.
#![deny(unsafe_op_in_unsafe_fn)]

mod aggregate;
mod calls;
pub mod process;
mod static_data;

pub use aggregate::{read_field, write_field};
pub use calls::FnValue;
pub use static_data::{StaticAddr, read_baked};
