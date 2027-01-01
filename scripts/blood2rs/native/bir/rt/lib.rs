//! Compatibility entry for standalone runtime tests; Cargo and the driver use `src/lib.rs`.
#[path = "src/lib.rs"]
mod runtime;
pub use runtime::*;
