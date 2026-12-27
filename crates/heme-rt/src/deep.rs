//! Values that contain values of their own type. Blood frees them without recursion, so a very deep one
//! does not need stack. The glue of Rust recurses, so such types have a `Drop` that hands their
//! children to `free` before the glue finds them.
use crate::{Map, Set, Str};
use std::cell::Cell;

thread_local! {
    static LEVEL: Cell<u32> = const { Cell::new(0) };
}

/// A value and the copy of it that still lacks the children.
pub type Pair<'a, T> = (&'a T, &'a mut T);

/// A value that owns nothing, to leave behind where another one is taken out. A type with a `Drop`
/// cannot be taken apart otherwise.
pub trait Hollow {
    fn hollow() -> Self;
}
macro_rules! hollow {
    ($($t:ty)*) => {$(
        impl Hollow for $t {
            #[inline]
            fn hollow() -> Self {
                <$t>::default()
            }
        }
    )*};
}
hollow! { u8 u16 u32 u64 i8 i16 i32 i64 f32 f64 bool Str }
impl<T> Hollow for Vec<T> {
    #[inline]
    fn hollow() -> Self {
        Vec::new()
    }
}
impl<T> Hollow for Option<T> {
    #[inline]
    fn hollow() -> Self {
        None
    }
}
impl<T: Hollow> Hollow for Box<T> {
    fn hollow() -> Self {
        Box::new(T::hollow())
    }
}
impl<A: Hollow, B: Hollow> Hollow for (A, B) {
    #[inline]
    fn hollow() -> Self {
        (A::hollow(), B::hollow())
    }
}
impl<K, V> Hollow for Map<K, V> {
    fn hollow() -> Self {
        Map::new()
    }
}
impl<K> Hollow for Set<K> {
    fn hollow() -> Self {
        Set::new()
    }
}
impl Hollow for crate::Number {
    #[inline]
    fn hollow() -> Self {
        crate::Number { text: Str::new() }
    }
}
