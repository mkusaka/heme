//! The errors of a function that fails in several ways.
//!
//! Blood writes them as a set, `fails { Malformed, Overflow }`. Here the members are sorted by the name of the type,
//! so that the same set is the same type everywhere. There is no `From`: two members may be equal in generic code.
use crate::{Piece, Str};
use std::convert::Infallible;
use std::fmt;

/// The result of a function that fails only as its argument does, for an argument that never fails.
#[inline(always)]
pub fn sure<T>(r: Result<T, Infallible>) -> T {
    match r {
        Ok(v) => v,
    }
}

macro_rules! one_of {
    ($($n:ident: $($v:ident)*;)*) => {$(
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum $n<$($v),*> {
            $($v($v)),*
        }
        impl<$($v: fmt::Debug),*> fmt::Debug for $n<$($v),*> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self { $($n::$v(e) => e.fmt(f)),* }
            }
        }
        impl<$($v: fmt::Display),*> fmt::Display for $n<$($v),*> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self { $($n::$v(e) => e.fmt(f)),* }
            }
        }
        impl<$($v: std::error::Error),*> std::error::Error for $n<$($v),*> {}
        impl<$($v: Piece),*> Piece for $n<$($v),*> {
            fn size(&self) -> usize {
                match self { $($n::$v(e) => e.size()),* }
            }
            fn put(&self, s: &mut Str) {
                match self { $($n::$v(e) => e.put(s)),* }
            }
        }
    )*};
}
one_of! {
    OneOf2: A B;
    OneOf3: A B C;
    OneOf4: A B C D;
    OneOf5: A B C D E;
    OneOf6: A B C D E F;
    OneOf7: A B C D E F G;
}
