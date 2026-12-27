//! `std.path`: what has no body in Blood.
use crate::Bytes;
pub use crate::made::path::*;

/// The text of bytes that came out of a text at the edges of its scalars.
pub fn path_raw_str(b: &[u8]) -> crate::Str {
    text(b.to_vec())
}
/// The text of the first `len` bytes of a buffer.
pub fn path_buf_into_str(mut b: Bytes, len: u64) -> crate::Str {
    b.truncate(len as usize);
    text(b)
}
/// Makes room for `new_cap` bytes. The first `used` stay.
pub fn path_grow_u8(b: &mut Bytes, _used: u64, new_cap: u64) {
    b.resize(new_cap as usize, 0);
}
fn text(b: Bytes) -> crate::Str {
    crate::Str::from_utf8(b).expect("checked UTF-8")
}
