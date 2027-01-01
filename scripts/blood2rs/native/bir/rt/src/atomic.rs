//! Naturally aligned atomics with orderings selected by the Blood backend.
use core::ptr;
pub use core::sync::atomic::Ordering;
use core::sync::atomic::{AtomicU8, AtomicU16, AtomicU32, AtomicU64};

#[derive(Clone, Copy)]
pub enum Rmw {
    Xchg,
    Add,
    Sub,
    And,
    Or,
    Xor,
}

pub fn fence(order: Ordering) {
    if order != Ordering::Relaxed {
        core::sync::atomic::fence(order);
    }
}

macro_rules! word {
    ($module:ident, $word:ty, $atomic:ty) => {
        pub mod $module {
            use super::*;

            #[inline]
            pub fn load(addr: u64, order: Ordering) -> $word {
                let p = ptr::with_exposed_provenance_mut(addr as usize);
                // SAFETY: BIR provides a live, naturally aligned atomic word and uses only
                // matching-size accesses, with no conflicting non-atomic accesses.
                unsafe { <$atomic>::from_ptr(p).load(order) }
            }

            #[inline]
            pub fn store(addr: u64, value: $word, order: Ordering) {
                let p = ptr::with_exposed_provenance_mut(addr as usize);
                // SAFETY: BIR provides a live, naturally aligned writable word, with no
                // conflicting non-atomic or mismatched-size accesses.
                unsafe { <$atomic>::from_ptr(p).store(value, order) }
            }

            #[inline]
            pub fn rmw(addr: u64, value: $word, op: Rmw, order: Ordering) -> $word {
                let p = ptr::with_exposed_provenance_mut(addr as usize);
                // SAFETY: BIR provides a live, writable atomic word with matching width and
                // alignment and obeys the atomic aliasing contract for the operation.
                let cell = unsafe { <$atomic>::from_ptr(p) };
                match op {
                    Rmw::Xchg => cell.swap(value, order),
                    Rmw::Add => cell.fetch_add(value, order),
                    Rmw::Sub => cell.fetch_sub(value, order),
                    Rmw::And => cell.fetch_and(value, order),
                    Rmw::Or => cell.fetch_or(value, order),
                    Rmw::Xor => cell.fetch_xor(value, order),
                }
            }

            #[inline]
            pub fn compare_exchange(
                addr: u64,
                expected: $word,
                desired: $word,
                ok: Ordering,
                fail: Ordering,
            ) -> ($word, bool) {
                let p = ptr::with_exposed_provenance_mut(addr as usize);
                // SAFETY: The checked atomic compare-exchange provides a live writable word
                // of the specified width and alignment, accessed under the atomic contract.
                match unsafe { <$atomic>::from_ptr(p) }
                    .compare_exchange(expected, desired, ok, fail)
                {
                    Ok(old) => (old, true),
                    Err(old) => (old, false),
                }
            }
        }
    };
}

word!(word_u8, u8, AtomicU8);
word!(word_u16, u16, AtomicU16);
word!(word_u32, u32, AtomicU32);
word!(word_u64, u64, AtomicU64);

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! check_width {
        ($name:ident, $module:ident, $word:ty) => {
            #[test]
            fn $name() {
                let mut word: $word = 0;
                let addr = (&raw mut word).expose_provenance() as u64;
                $module::store(addr, 0b1100, Ordering::Release);
                assert_eq!($module::load(addr, Ordering::Acquire), 0b1100);
                assert_eq!(
                    $module::rmw(addr, 0b0011, Rmw::Or, Ordering::AcqRel),
                    0b1100
                );
                assert_eq!(
                    $module::rmw(addr, 0b1010, Rmw::And, Ordering::Acquire),
                    0b1111
                );
                assert_eq!(
                    $module::rmw(addr, 0b0011, Rmw::Xor, Ordering::Release),
                    0b1010
                );
                assert_eq!($module::rmw(addr, 2, Rmw::Add, Ordering::Relaxed), 9);
                assert_eq!($module::rmw(addr, 3, Rmw::Sub, Ordering::SeqCst), 11);
                assert_eq!($module::rmw(addr, 13, Rmw::Xchg, Ordering::AcqRel), 8);
                assert_eq!(
                    $module::compare_exchange(addr, 10, 14, Ordering::AcqRel, Ordering::Acquire),
                    (13, false)
                );
                assert_eq!(
                    $module::compare_exchange(addr, 13, 14, Ordering::SeqCst, Ordering::Acquire),
                    (13, true)
                );
                assert_eq!($module::load(addr, Ordering::Relaxed), 14);
            }
        };
    }
    check_width!(operations_8, word_u8, u8);
    check_width!(operations_16, word_u16, u16);
    check_width!(operations_32, word_u32, u32);
    check_width!(operations_64, word_u64, u64);
}
