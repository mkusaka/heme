//! Machine operations for verified, closed Blood BIR. These interfaces are not
//! a sandbox or a memory-safe API for arbitrary Rust callers: their contracts
//! are the same as the Blood backend's, including trusted std runtime code.
#![deny(unsafe_op_in_unsafe_fn)]

pub mod ffi;
pub mod memory;
