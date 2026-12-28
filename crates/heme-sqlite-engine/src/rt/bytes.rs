//! Bytes with the names and the growth that the engine is written against.
pub use super::copy::copy_bytes as copy_into;
pub use heme_rt::{
    copy_bytes, copy_within, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le,
    load_u64_be, load_u64_le, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be,
    store_u32_le, store_u64_be, store_u64_le, swap_remove_at, view_span,
};

/// Appends to a `Bytes` with the growth of Blood's: 64 bytes at first, then twice as much. A `Vec`
/// starts with just what the first piece needs, so that the second piece allocates again.
pub trait BytesExt {
    /// `Bytes.push_byte`.
    fn push_byte(&mut self, x: u8);
    /// `Bytes.push_bytes`.
    fn push_bytes(&mut self, xs: &[u8]);
    /// `Bytes.reserve`: an empty buffer takes what is asked for, but at least 64 bytes. Any other
    /// doubles until there is room.
    fn make_room(&mut self, spare: u64);
}

impl BytesExt for Vec<u8> {
    #[inline(always)]
    fn push_byte(&mut self, x: u8) {
        heme_rt::push_byte(self, x);
    }
    #[inline(always)]
    fn push_bytes(&mut self, xs: &[u8]) {
        heme_rt::push_bytes(self, xs);
    }
    #[inline(always)]
    fn make_room(&mut self, spare: u64) {
        heme_rt::bytes_reserve(self, spare);
    }
}

/// Append `src`, growing the way Blood's buffers grow.
///
/// The engine charges a spool's capacity against its memory budget, so where a
/// statement hits the limit depends on this growth: at least 64 bytes at
/// first, then doubling whatever block the allocator's size class gave.
pub fn push_counted(b: &mut Vec<u8>, src: &[u8]) {
    const CLASSES: [usize; 15] = [
        24, 56, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536, 2048, 3072, 4096,
    ];
    let want = b.len() + src.len();
    let cap = b.capacity();
    if want > cap {
        let next = if cap == 0 {
            want.max(64)
        } else {
            let mut next = cap * 2;
            while next < want {
                next *= 2;
            }
            let block = CLASSES.into_iter().find(|&c| c >= cap).unwrap_or(cap);
            if next <= block {
                next
            } else {
                next.max(block * 2)
            }
        };
        b.reserve_exact(next - b.len());
    }
    b.extend_from_slice(src);
}
