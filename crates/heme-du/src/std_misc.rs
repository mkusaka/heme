//! Small functions of Blood's standard library.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed {
    pub at: usize,
}

/// The first `c` in `d[from..to]`, or `to`.
#[inline]
pub fn find_byte(d: &[u8], from: usize, to: usize, c: u8) -> usize {
    memchr::memchr(c, &d[from..to]).map_or(to, |i| from + i)
}
#[inline(always)]
pub fn load_u64_le(d: &[u8], at: usize) -> usize {
    let mut word = [0; 8];
    word.copy_from_slice(&d[at..at + 8]);
    u64::from_le_bytes(word) as usize
}
#[inline(always)]
pub fn load_u64_be(d: &[u8], at: usize) -> usize {
    load_u64_le(d, at).swap_bytes()
}
pub fn validate_utf8(d: &[u8]) -> Result<(), Malformed> {
    std::str::from_utf8(d).map(drop).map_err(|e| Malformed {
        at: e.valid_up_to(),
    })
}
/// The length of the UTF-8 character at `at`.
pub fn utf8_step(d: &[u8], at: usize) -> Result<usize, Malformed> {
    let len = match d[at] {
        0..0x80 => 1,
        0x80..0xe0 => 2,
        0xe0..0xf0 => 3,
        _ => 4,
    };
    let end = (at + len).min(d.len());
    std::str::from_utf8(&d[at..end]).map_or(Err(Malformed { at }), |_| Ok(len))
}
pub fn from_utf8_lossy(d: &[u8]) -> String {
    String::from_utf8_lossy(d).into_owned()
}
pub fn is_ascii_digit(b: u8) -> bool {
    b.is_ascii_digit()
}
pub fn ascii_lower(b: u8) -> u8 {
    b.to_ascii_lowercase()
}
pub fn hex_digit_lower(v: u8) -> u8 {
    b"0123456789abcdef"[usize::from(v & 15)]
}
/// Appends `x` in decimal.
pub fn push_u64(out: &mut Vec<u8>, mut x: usize) {
    let mut digits = [0; 20];
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + (x % 10) as u8;
        x /= 10;
        if x == 0 {
            break;
        }
    }
    out.extend_from_slice(&digits[at..]);
}
pub fn push_i64(out: &mut Vec<u8>, x: i64) {
    if x < 0 {
        out.push(b'-');
    }
    push_u64(out, x.unsigned_abs() as usize);
}

/// Nanoseconds of the clock that also times the terminal.
#[inline]
pub fn now_ns() -> usize {
    heme_terminal::host::now() as usize
}

/// The last character boundary of `s` at or before `at`.
pub fn floor_char_boundary(s: &str, mut at: usize) -> usize {
    if at >= s.len() {
        return s.len();
    }
    while !s.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// Standard output behind a buffer of 64 KiB.
#[derive(Debug, Default)]
pub struct StdoutWriter {
    buf: Vec<u8>,
}
pub const STDOUT_BUFFER_BYTES: usize = 65_536;

impl StdoutWriter {
    pub fn new() -> StdoutWriter {
        StdoutWriter {
            buf: Vec::with_capacity(STDOUT_BUFFER_BYTES),
        }
    }
    pub fn flush(&mut self) -> Result<(), sys::IoError> {
        if !self.buf.is_empty() {
            sys::Stdio::write_out(&self.buf)?;
            self.buf.clear();
        }
        Ok(())
    }
    pub fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), sys::IoError> {
        if bytes.is_empty() {
            return Ok(());
        }
        if bytes.len() >= STDOUT_BUFFER_BYTES {
            self.flush()?;
            return sys::Stdio::write_out(bytes);
        }
        let full = self.buf.len() >= STDOUT_BUFFER_BYTES - bytes.len();
        self.buf.extend_from_slice(bytes);
        if full {
            self.flush()?;
        }
        Ok(())
    }
}
