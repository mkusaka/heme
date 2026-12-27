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

/// `std.buf.reserve` and `std.Vec.reserve`: room for exactly `spare` more items, rounded up to the
/// class of the block. `Vec::reserve` would double instead.
#[inline]
pub fn buf_reserve<T>(v: &mut Vec<T>, spare: u64) {
    let want = v.len() + spare as usize;
    if want > v.capacity() {
        v.reserve_exact(class_span(want, size_of::<T>()) - v.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
