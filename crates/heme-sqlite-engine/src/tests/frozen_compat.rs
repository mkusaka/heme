use super::*;

// Test-only names the frozen public tests (and their same-file helpers) use
// that the island spells differently or no longer needs in the library. Each
// is a value or a byte constructor, never writer logic.
/// Frozen snapshot_guard.blood's names for the guarded lock span.
pub const SQLITE_LOCK_START: u64 = GUARD_LOCK_START;

pub const SQLITE_LOCK_LEN: u64 = GUARD_LOCK_LEN;

/// Frozen journal.blood's zero-filled byte image.
pub fn zero_image(len: u64) -> Vec<u8> {
    let b = vec![0; len as usize];
    b
}

/// Frozen pack.blood's in-place big-endian store.
pub fn put_be32(b: &mut Vec<u8>, at: u64, v: u32) {
    b[at as usize] = (v >> 24) as u8;
    b[(at + 1) as usize] = ((v >> 16) & 0xff) as u8;
    b[(at + 2) as usize] = ((v >> 8) & 0xff) as u8;
    b[(at + 3) as usize] = (v & 0xff) as u8;
}

/// Frozen journal.blood's quiet close of an optional raw descriptor.
pub fn close_file(raw: Option<i32>) {
    if let Some(fd) = raw {
        close_quiet(Fd { raw: fd });
    }
}
