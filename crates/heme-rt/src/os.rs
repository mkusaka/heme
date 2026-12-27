//! `std.os`: what is not translated with the rest of it.
pub use crate::made::os::*;
pub use crate::term_exit::std_os::term_winsize; // both have it
pub use crate::term_exit::std_os::*;
pub use crate::{Errno, Fd};

/// Whether this is Linux. The translated code asks `cfg!` itself.
pub const fn linux() -> bool {
    cfg!(target_os = "linux")
}
