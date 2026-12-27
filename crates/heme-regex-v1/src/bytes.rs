//! The byte, text and hashing helpers of Blood's `std` that `pkg/regex` relies on.
pub mod ops;
pub mod set;

pub use ops::*;
pub use set::*;

pub const FNV_BASIS: usize = 0xcbf2_9ce4_8422_2325;
pub const FNV_PRIME: usize = 0x100_0000_01b3;

/// Input that breaks off or is not valid UTF-8 at `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed {
    pub at: usize,
}

#[inline(always)]
pub fn load_u16_le(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(*d[at..at + 2].first_chunk().unwrap())
}
#[inline(always)]
pub fn load_u32_le(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(*d[at..at + 4].first_chunk().unwrap())
}
#[inline(always)]
pub fn load_u64_le(d: &[u8], at: usize) -> usize {
    u64::from_le_bytes(*d[at..at + 8].first_chunk().unwrap()) as usize
}
#[inline(always)]
pub fn store_u16_le(d: &mut [u8], at: usize, v: u16) {
    d[at..at + 2].copy_from_slice(&v.to_le_bytes());
}
#[inline(always)]
pub fn store_u32_le(d: &mut [u8], at: usize, v: u32) {
    d[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
#[inline(always)]
pub fn store_u64_le(d: &mut [u8], at: usize, v: usize) {
    d[at..at + 8].copy_from_slice(&(v as u64).to_le_bytes());
}

#[inline]
pub fn is_ascii(d: &[u8]) -> bool {
    d.is_ascii()
}
#[inline(always)]
pub fn ascii_lower(b: u8) -> u8 {
    b.to_ascii_lowercase()
}
#[inline(always)]
pub fn is_ascii_alpha(b: u8) -> bool {
    b.is_ascii_alphabetic()
}
#[inline(always)]
pub fn is_ascii_digit(b: u8) -> bool {
    b.is_ascii_digit()
}
#[inline(always)]
pub fn is_ascii_alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}
pub fn hex_nibble(b: u8) -> Option<u8> {
    (b as char).to_digit(16).map(|d| d as u8)
}
pub fn hex_digit_upper(v: usize) -> u8 {
    b"0123456789ABCDEF"[v & 15]
}
/// The value of a digit in any base up to 36, or 255 for any other byte.
pub fn digit_value(b: u8) -> u8 {
    (b as char).to_digit(36).map_or(255, |d| d as u8)
}

/// Bytes in the UTF-8 encoding that starts with `lead`, from the leading byte alone.
#[inline(always)]
pub fn scalar_len(lead: u8) -> usize {
    if lead < 128 {
        1
    } else if lead < 224 {
        2
    } else if lead < 240 {
        3
    } else {
        4
    }
}
/// The scalar at byte `at` of `s`.
pub fn scalar_at(s: &str, at: usize) -> u32 {
    s[at..].chars().next().unwrap() as u32
}
pub fn from_scalar(c: u32) -> String {
    char::from_u32(c)
        .unwrap_or(char::REPLACEMENT_CHARACTER)
        .into()
}
pub fn from_utf8_lossy(d: &[u8]) -> String {
    String::from_utf8_lossy(d).into_owned()
}
/// The simple lowercase mapping.
pub fn lower_char(c: u32) -> u32 {
    if c == 0x130 {
        // The only scalar whose full mapping is longer than its simple one.
        return 0x69;
    }
    let Some(ch) = char::from_u32(c) else {
        return c;
    };
    let mut l = ch.to_lowercase();
    match (l.next(), l.next()) {
        (Some(x), None) => x as u32,
        _ => c,
    }
}
pub fn is_whitespace(c: u32) -> bool {
    char::from_u32(c).is_some_and(char::is_whitespace)
}

/// Validates the UTF-8 scalar at `d[i]` and returns its width, or where it breaks.
pub fn utf8_step(d: &[u8], i: usize) -> Result<usize, Malformed> {
    let b = d[i];
    if b < 128 {
        return Ok(1);
    }
    let tail = |at: usize, lo: u8, hi: u8| match d.get(at) {
        Some(b) if (lo..=hi).contains(b) => Ok(()),
        _ => Err(Malformed { at }),
    };
    let (lo, hi) = match b {
        0xE0 => (0xA0, 0xBF),
        0xED => (0x80, 0x9F),
        0xF0 => (0x90, 0xBF),
        0xF4 => (0x80, 0x8F),
        0xC2..=0xF4 => (0x80, 0xBF),
        _ => return Err(Malformed { at: i }),
    };
    tail(i + 1, lo, hi)?;
    let width = scalar_len(b);
    for k in 2..width {
        tail(i + k, 0x80, 0xBF)?;
    }
    Ok(width)
}
/// The first byte that does not fit. A sequence that breaks off names the byte that should have continued it,
/// or the end of `d`; `Utf8Error::valid_up_to` is the start of that sequence.
fn malformed(d: &[u8], e: std::str::Utf8Error) -> Malformed {
    let at = e.valid_up_to();
    utf8_step(d, at).err().unwrap_or(Malformed { at })
}
pub fn validate_utf8(d: &[u8]) -> Result<(), Malformed> {
    std::str::from_utf8(d)
        .map(|_| ())
        .map_err(|e| malformed(d, e))
}
pub fn to_str(d: &[u8]) -> Result<String, Malformed> {
    std::str::from_utf8(d)
        .map(str::to_string)
        .map_err(|e| malformed(d, e))
}
/// Writes `c` as UTF-8 at `at` and returns its width.
pub fn encode_utf8_at(d: &mut [u8], at: usize, c: u32) -> Result<usize, Malformed> {
    let ch = char::from_u32(c).ok_or(Malformed { at })?;
    Ok(ch.encode_utf8(&mut d[at..]).len())
}
