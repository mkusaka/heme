//! Machine-data operations for checked, generated Blood programs.
//!
//! This is an internal backend boundary, not a safe general-purpose memory API.
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(not(target_pointer_width = "64"))]
compile_error!("the BIR runtime uses Blood's 64-bit native layouts");

mod aggregate;
pub mod atomic;
pub mod budget;
pub mod calls;
pub mod checksum;
pub mod cpu_features;
pub mod crypto_aes_ctr;
pub mod crypto_ghash;
pub mod crypto_sha256;
pub mod crypto_sha512;
pub mod ffi;
mod headers;
pub mod lane_mask;
pub mod memory;
pub mod numeric;
pub mod ownership;
pub mod park;
mod places;
pub mod process;
#[cfg(unix)]
pub mod test_report;
#[cfg(unix)]
pub mod recursive_cell;
#[cfg(unix)]
pub mod recursive_clone;
pub mod recursive_drop;
mod sequences;
mod static_data;
#[cfg(unix)]
pub mod test_check;
pub mod thread;
#[cfg(all(
    target_pointer_width = "64",
    any(target_os = "macos", target_os = "linux", target_os = "android")
))]
mod thread_altstack;
pub mod unwind;
pub mod volatile;

pub use aggregate::{read_field, write_field};
pub use headers::{Buf, Str};
pub use places::{P, Slot};
pub use sequences::Slice;
pub use static_data::{StaticAddr, check_baked_extent, read_baked, read_baked_at};
