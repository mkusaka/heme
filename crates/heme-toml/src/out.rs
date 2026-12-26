//! Appending short pieces to the output.

/// Appends `src`. The capacity check is one comparison, and up to 32 bytes are copied inline.
#[inline(always)]
pub fn put(out: &mut Vec<u8>, src: &[u8]) {
    let (len, n) = (out.len(), src.len());
    if out.capacity() - len < n {
        out.reserve(n);
    }
    // SAFETY: there is room for `n` bytes behind `len`. Every copy stays inside `src` and that
    // room, and together the copies initialize all `n` bytes.
    unsafe {
        let (from, to) = (src.as_ptr(), out.as_mut_ptr().add(len));
        match n {
            0..=3 => {
                for i in 0..n {
                    *to.add(i) = *from.add(i);
                }
            }
            4..=7 => ends::<4>(from, to, n),
            8..=16 => ends::<8>(from, to, n),
            17..=32 => ends::<16>(from, to, n),
            _ => std::ptr::copy_nonoverlapping(from, to, n),
        }
        out.set_len(len + n);
    }
}

/// Copies the first and the last `N` of `n` bytes, which overlap when `n < 2 * N`.
///
/// # Safety
/// `N <= n <= 2 * N`, and `n` bytes are readable at `from` and writable at `to`.
#[inline(always)]
unsafe fn ends<const N: usize>(from: *const u8, to: *mut u8, n: usize) {
    // SAFETY: both ranges are inside the `n` bytes the caller promises.
    unsafe {
        let last = from.add(n - N).cast::<[u8; N]>().read_unaligned();
        to.cast::<[u8; N]>()
            .write_unaligned(from.cast::<[u8; N]>().read_unaligned());
        to.add(n - N).cast::<[u8; N]>().write_unaligned(last);
    }
}

/// Appends the parts one after the other.
#[inline(always)]
pub fn put_all<const N: usize>(out: &mut Vec<u8>, parts: [&[u8]; N]) {
    for part in parts {
        put(out, part);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn put_copies_every_length() {
        let src: Vec<u8> = (0..100).collect();
        for n in 0..100 {
            let mut out = vec![7];
            super::put(&mut out, &src[..n]);
            super::put(&mut out, &src[100 - n..]);
            assert_eq!(out, [&[7], &src[..n], &src[100 - n..]].concat());
        }
    }
}
