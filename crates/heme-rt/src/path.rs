//! `std.path`: what has no body in Blood.
use crate::Bytes;
pub use crate::made::path::*;

/// The text of bytes that came out of a text at the edges of its scalars.
#[inline]
pub fn path_raw_str(b: &[u8]) -> crate::Str {
    crate::Str::from(crate::raw_str_view(b))
}
/// The text of the first `len` bytes of a buffer.
pub fn path_buf_into_str(b: Bytes, len: u64) -> crate::Str {
    crate::text_into_str(b, len)
}
/// Makes room for `new_cap` bytes. The first `used` stay.
pub fn path_grow_u8(b: &mut Bytes, _used: u64, new_cap: u64) {
    b.resize(new_cap as usize, 0);
}
