//! `std.hash`. BLAKE3 is the crate `heme-blake3`, a port of the same functions; the rest is translated.
pub use crate::made::hash::*;

pub const BLAKE3_CHUNK_LEN: u64 = 1024;

/// `std.hash.Blake3`, without keys.
pub struct Blake3(heme_blake3::Hasher);
/// The state is not shown. Structs of programs that hold it derive `Debug`.
impl std::fmt::Debug for Blake3 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Blake3")
    }
}
impl Blake3 {
    pub fn new() -> Blake3 {
        Blake3(heme_blake3::Hasher::new())
    }
    pub fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }
    pub fn finish(&self) -> [u8; 32] {
        self.0.finish()
    }
}
impl Default for Blake3 {
    fn default() -> Blake3 {
        Blake3::new()
    }
}

pub fn blake3(bytes: &[u8]) -> [u8; 32] {
    heme_blake3::hash(bytes)
}
pub fn blake3_chunk_cv(bytes: &[u8], counter: u64) -> [u32; 8] {
    heme_blake3::chunk_cv(bytes, counter)
}
pub fn blake3_subtree_cv(bytes: &[u8], counter: u64) -> [u32; 8] {
    heme_blake3::subtree_cv(bytes, counter)
}
pub fn blake3_parent_cv(left: [u32; 8], right: [u32; 8]) -> [u32; 8] {
    heme_blake3::parent_cv(&left, &right)
}
pub fn blake3_parent_root(left: [u32; 8], right: [u32; 8]) -> [u8; 32] {
    heme_blake3::parent_root(&left, &right)
}
