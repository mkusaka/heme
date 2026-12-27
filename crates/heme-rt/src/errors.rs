//! What the errors of std say when a test ends with one.
use crate::{Errno, IoError};
use std::fmt;

macro_rules! errors {
    ($($name:ident)*) => {$(
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Debug::fmt(self, f)
            }
        }
        impl std::error::Error for $name {}
    )*};
}
errors! { Errno }
impl std::error::Error for IoError {}
