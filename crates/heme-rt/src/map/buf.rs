//! How Blood sizes the block of a growing list (`std/rt/buf.blood`).

/// Bytes that a block of each class has for items (`buf_class_span_flags`).
const CLASSES: [usize; 15] = [
    24, 56, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536, 2048, 3072, 4096,
];

/// Items that fit into the smallest class with room for `cap` of them. Larger blocks are exact.
#[inline]
pub fn class_span(cap: usize, item: usize) -> usize {
    if item == 0 {
        return cap;
    }
    let bytes = cap.saturating_mul(item);
    match CLASSES.iter().find(|&&c| bytes <= c) {
        Some(c) => c / item,
        None => cap,
    }
}

/// Gives `v` a block for exactly `cap` items. A block above 2 MiB is copied on macOS (see `heme-alloc`), and then only the items.
pub fn regrow<T>(v: &mut Vec<T>, cap: usize) {
    if cfg!(target_os = "macos") && v.capacity() * size_of::<T>() > 2 << 20 {
        let mut fresh = Vec::with_capacity(cap);
        fresh.append(v);
        *v = fresh;
    } else {
        v.reserve_exact(cap - v.len());
    }
}

/// `std.buf.reserve` and `std.Vec.reserve`: room for `spare` more items, rounded up to the class of
/// the block. A list without a block gets exactly that, where `Vec::reserve` would make room for 4.
/// Any other at least doubles, as Blood's compiler has it (`push_buf_grow_u8`).
#[inline]
pub fn buf_reserve<T>(v: &mut Vec<T>, spare: u64) {
    let want = v.len() + spare as usize;
    let cap = v.capacity();
    if want > cap {
        regrow(
            v,
            class_span(want.max(cap.saturating_mul(2)), size_of::<T>()),
        );
    }
}

/// `buf_push` as a method, so that `v.push_grown(v.len())` may read the list first.
pub trait PushGrown<T> {
    fn push_grown(&mut self, item: T);
}
impl<T> PushGrown<T> for Vec<T> {
    #[inline]
    fn push_grown(&mut self, item: T) {
        buf_push(self, item);
    }
}

/// `buf.push`. A full list grows to the next power of two of items, at least 4, and to the class of that block.
#[inline]
pub fn buf_push<T>(v: &mut Vec<T>, item: T) {
    if v.len() == v.capacity() {
        grow(v);
    }
    v.push(item);
}

#[cold]
#[inline(never)]
fn grow<T>(v: &mut Vec<T>) {
    let want = (v.len() + 1).next_power_of_two().max(4);
    regrow(v, class_span(want, size_of::<T>()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_grows_to_a_power_of_two() {
        let mut v: Vec<[u64; 4]> = Vec::new();
        buf_reserve(&mut v, 9);
        assert_eq!(v.capacity(), 12);
        let mut seen = vec![12];
        for i in 0..1000 {
            buf_push(&mut v, [i; 4]);
            if seen.last() != Some(&v.capacity()) {
                seen.push(v.capacity());
            }
        }
        assert_eq!(seen, [12, 16, 32, 64, 128, 256, 512, 1024]);
        assert!(v.iter().enumerate().all(|(i, x)| *x == [i as u64; 4]));
    }

    /// Capacities as a program built with Blood reports them.
    #[test]
    fn a_full_list_grows_to_the_room_of_its_block() {
        fn rooms<T: Clone>(item: T, n: usize) -> Vec<usize> {
            let (mut v, mut seen) = (Vec::new(), vec![]);
            for _ in 0..n {
                v.push_grown(item.clone());
                if seen.last() != Some(&v.capacity()) {
                    seen.push(v.capacity());
                }
            }
            seen
        }
        assert_eq!(rooms(0_u64, 600), [7, 8, 16, 32, 64, 128, 256, 512, 1024]);
        assert_eq!(rooms([0_u64; 10], 40), [4, 9, 19, 38, 64]);
        assert_eq!(rooms([0_u64; 9], 40), [5, 10, 21, 42]);
        assert_eq!(rooms((), 3), [usize::MAX]);
    }

    #[test]
    fn reserve_fills_the_class_and_is_exact_above_it() {
        for (item, want, got) in [
            (16, 95, 96),
            (8, 96, 96),
            (4, 95, 96),
            (1, 1, 24),
            (24, 1, 1),
            (24, 2, 2),
            (24, 3, 4),
            (8, 513, 513),
        ] {
            assert_eq!(class_span(want, item), got, "{want} items of {item} bytes");
        }
        let mut v = vec![1u64; 3];
        buf_reserve(&mut v, 1000);
        assert_eq!(v.capacity(), 1003);
        buf_reserve(&mut v, 1000);
        assert_eq!(v.capacity(), 1003);
    }

    /// Capacities as a program built with Blood reports them. Without the doubling, a list that
    /// makes room for each group of items is copied once for each group.
    #[test]
    fn reserve_doubles_a_list_that_has_a_block() {
        let (mut v, mut seen) = (Vec::<u32>::new(), vec![]);
        for _ in 0..300 {
            buf_reserve(&mut v, 100);
            for _ in 0..100 {
                buf_push(&mut v, 1);
            }
            if seen.last() != Some(&v.capacity()) {
                seen.push(v.capacity());
            }
        }
        assert_eq!(seen, [128, 256, 512, 1024, 2048, 4096, 8192, 16384, 32768]);
    }
}
