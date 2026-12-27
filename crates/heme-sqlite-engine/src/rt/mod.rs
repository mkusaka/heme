//! The parts of Blood's `std` the engine is written against.
//!
//! Names and semantics follow Blood: offsets and lengths are `u64`, loads and
//! stores take a slice plus an offset, and file calls take a raw descriptor.

pub mod bytes;
mod copy;
mod decimal;
pub mod eq;
mod find;
mod fixed;
mod float;
pub mod fs;
mod int;
mod json;
#[cfg(test)]
pub mod layers;
pub mod num;
pub mod path;
pub mod rand;
pub mod scope;
pub mod secure_map;
pub mod shm;
#[cfg(test)]
pub mod sim;
pub mod simd;
pub mod sort;
#[cfg(test)]
mod std_tests;
#[cfg(test)]
pub mod tape;
#[cfg(test)]
pub mod testing;
pub mod text;
pub mod time;
pub mod utf8;

use std::sync::OnceLock;
use std::time::Instant;

/// A growable byte buffer (`std.bytes.Bytes`).
pub type Bytes = Vec<u8>;

/// A keyed lookup or a pop that found nothing (`std.NotFound`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotFound;

/// Input that does not spell the asked type (`std.Malformed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

/// Checked arithmetic that left its type's range (`std.Overflow`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overflow;

/// Why a number did not parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    Malformed,
    Overflow,
}

macro_rules! plain_error {
    ($($name:ident => $text:literal),*) => {$(
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str($text)
            }
        }
        impl std::error::Error for $name {}
    )*};
}
plain_error!(NotFound => "not found", Malformed => "malformed input", Overflow => "integer overflow");

impl From<heme_rt::OneOf2<heme_rt::Malformed, heme_rt::Overflow>> for ParseError {
    #[inline(always)]
    fn from(e: heme_rt::OneOf2<heme_rt::Malformed, heme_rt::Overflow>) -> Self {
        match e {
            heme_rt::OneOf2::A(_) => Self::Malformed,
            heme_rt::OneOf2::B(_) => Self::Overflow,
        }
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for ParseError {}

/// A dense identifier that indexes a table (`std.arena.Ordinal`).
pub trait DenseId: Copy {
    fn of(value: u64) -> Self;
    fn index(&self) -> u64;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Linux,
    MacOs,
    Windows,
    Wasm,
}

/// The target system. Systems other than Linux and macOS take the paths Blood
/// gives platforms without open-file-description locks.
#[inline]
pub const fn target_os() -> Os {
    if cfg!(target_os = "linux") {
        Os::Linux
    } else if cfg!(target_os = "macos") {
        Os::MacOs
    } else {
        Os::Wasm
    }
}

/// Nanoseconds on a monotonic clock.
pub fn now_ns() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    // One, not zero: a zero deadline means "do not wait".
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64 + 1
}

pub const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
