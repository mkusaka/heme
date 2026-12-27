//! Translated from `std.sort`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sort.blood
/// Stably sorts `xs` in place by keys returned from `key`, calling `key` once per item when
/// `xs.len() >= 2` (`O(n)` extractions instead of `O(n log n)`). Empty and single-element slices
/// return immediately without invoking `key` (so a fallible `key` does not run on a singleton).
/// Equal keys keep their original order, neither `T` nor `K` needs `Copy` or `Clone`, slices of
/// length `<= 2` allocate nothing, and already-sorted inputs skip sorting and permuting. If `key`
/// fails on any item, `xs` is left untouched.
pub fn sort_by_key<E, T, K: Ord>(
    xs: &mut [T],
    mut key: impl FnMut(&T) -> Result<K, E>,
) -> Result<(), E> {
    let n: u64 = xs.len() as u64;
    if n < 2 {
        return Ok(());
    }
    if n == 2 {
        let k0: K = key(&xs[0])?;
        let k1: K = key(&xs[1])?;
        if matches!(k1.cmp(&k0), Ordering::Less) {
            rt::slice_swap_raw::<T>(xs, 0, 1);
        }
        return Ok(());
    }
    if n <= u32::MAX as u64 && rt::perf::steps() == 0 && rt::sort_radix_key_kind::<K>() != 0 {
        if n <= 32 {
            rt::sort_small_raw::<_, T, K>(xs, &mut key)?;
        } else {
            rt::sort_big_raw::<_, T, K>(xs, &mut key)?;
        }
        return Ok(());
    }
    if n <= u32::MAX as u64 {
        let mut pairs: Vec<KeyIdx32<K>> = Vec::with_capacity(n as usize);
        let mut sorted: bool = true;
        for i in 0..n {
            let k: K = key(&xs[i as usize])?;
            pairs.push(KeyIdx32::<K> {
                key: k,
                idx: i as u32,
            });
            if sorted
                && i > 0
                && matches!(
                    pairs[i as usize].key.cmp(&pairs[(i - 1) as usize].key),
                    Ordering::Less
                )
            {
                sorted = false;
            }
        }
        if sorted {
            return Ok(());
        }
        rt::permute_key_idx32::<T, K>(xs, &mut pairs);
        Ok(())
    } else {
        rt::sort_by_key_idx64::<_, T, K>(xs, &mut key)
    }
}
