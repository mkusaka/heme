//! `std.Flags8`: a set of up to eight cases of an enum, in one byte.
use std::marker::PhantomData;

/// `std.BitFlags`, which Blood derives: a case is the bit of its place in the enum.
pub trait BitFlags {
    fn bit(self) -> u32;
}
impl BitFlags for crate::InterestFlag {
    fn bit(self) -> u32 {
        self as u32
    }
}
impl BitFlags for crate::Ready {
    fn bit(self) -> u32 {
        self as u32
    }
}

pub struct Flags8<E> {
    raw: u8,
    of: PhantomData<fn() -> E>,
}

impl<E> Clone for Flags8<E> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<E> Copy for Flags8<E> {}
impl<E> PartialEq for Flags8<E> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}
impl<E> Eq for Flags8<E> {}
impl<E> std::fmt::Debug for Flags8<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Flags8({:#b})", self.raw)
    }
}

const fn raw<E>(raw: u8) -> Flags8<E> {
    Flags8 {
        raw,
        of: PhantomData,
    }
}

impl<E> Flags8<E> {
    #[inline]
    pub fn empty() -> Self {
        raw(0)
    }
    #[inline]
    pub fn bits(self) -> u8 {
        self.raw
    }
    #[inline]
    pub fn is_empty(self) -> bool {
        self.raw == 0
    }
    #[inline]
    pub fn contains_all(self, other: Self) -> bool {
        self.raw & other.raw == other.raw
    }
    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        self.raw & other.raw != 0
    }
    #[inline]
    pub fn union(self, other: Self) -> Self {
        raw(self.raw | other.raw)
    }
    #[inline]
    pub fn intersection(self, other: Self) -> Self {
        raw(self.raw & other.raw)
    }
}
impl<E: BitFlags> Flags8<E> {
    #[inline]
    pub fn of(flag: E) -> Self {
        raw(1 << flag.bit())
    }
    #[inline]
    pub fn with(self, flag: E) -> Self {
        self.union(Self::of(flag))
    }
    #[inline]
    pub fn without(self, flag: E) -> Self {
        raw(self.raw & !(1 << flag.bit()))
    }
    #[inline]
    pub fn contains(self, flag: E) -> bool {
        self.contains_all(Self::of(flag))
    }
}
impl<E> std::fmt::Display for Flags8<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Flags8 {{ raw: {} }}", self.raw)
    }
}
crate::shown_piece!(crate::Interest, crate::ReadySet);
impl std::fmt::Display for crate::Interest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Interest {{ inner: {} }}", self.inner)
    }
}
impl std::fmt::Display for crate::ReadySet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ReadySet {{ inner: {} }}", self.inner)
    }
}
