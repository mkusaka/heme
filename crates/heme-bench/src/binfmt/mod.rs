//! Bounds-checked readers of untrusted executables: the part of Blood's `pkg/binfmt` that `bbench`
//! uses. Every read answers `Option`, so a truncated or hostile header is a value, never a panic.
#![allow(
    dead_code,
    reason = "headers are decoded whole, as upstream does, but not every field is used"
)]
pub mod elf64;
pub mod macho64;
pub mod pe;
#[cfg(test)]
mod tests;

fn array<const N: usize>(b: &[u8], at: u64) -> Option<[u8; N]> {
    b.get(usize::try_from(at).ok()?..)?.first_chunk().copied()
}
pub fn u16_le(b: &[u8], at: u64) -> Option<u16> {
    array(b, at).map(u16::from_le_bytes)
}
pub fn u32_le(b: &[u8], at: u64) -> Option<u32> {
    array(b, at).map(u32::from_le_bytes)
}
pub fn u64_le(b: &[u8], at: u64) -> Option<u64> {
    array(b, at).map(u64::from_le_bytes)
}

/// `b[at..at + len]`, or `None` when the span leaves the buffer.
pub fn span(b: &[u8], at: u64, len: u64) -> Option<&[u8]> {
    let rest = b.get(usize::try_from(at).ok()?..)?;
    rest.get(..usize::try_from(len).ok()?)
}

/// The text up to the first NUL, or all of it.
pub fn until_nul(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// The NUL-terminated string at `at`, reading at most `cap` bytes; `None` when `at` is outside.
pub fn cstr(b: &[u8], at: u64, cap: u64) -> Option<String> {
    let rest = b.get(usize::try_from(at).ok()?..)?;
    let cap = usize::try_from(cap).unwrap_or(usize::MAX).min(rest.len());
    Some(until_nul(&rest[..cap]))
}

/// Parses plain decimal digits, refusing an empty run, a sign, or a 64-bit overflow.
pub fn parse_decimal(digits: &str) -> Option<u64> {
    let plain = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    plain.then(|| digits.parse().ok()).flatten()
}
