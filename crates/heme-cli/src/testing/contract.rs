//! `std/cli/testing/contract.blood`.
use crate::*;

/// `prefix` followed by `tail` as raw argv bytes: `raw_arg("-f", [0xff])` is `-f\xff`.
pub fn raw_arg(prefix: &str, tail: &[u8]) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(prefix.len() + tail.len());
    rt::push_bytes(&mut b, prefix.as_bytes());
    rt::push_bytes(&mut b, tail);
    b
}

/// The exact sentence `std.cli` prints for a rejected argument, from its one formatter:
/// `argument <arg> is not valid UTF-8 (byte <at>: 0x<hh>)`.
pub fn bad_utf8(arg: u64, at: u64, byte: u8) -> Str {
    let e: Utf8Error = Utf8Error {
        index: arg,
        at,
        byte,
    };
    e.message()
}

/// The same sentence behind the tool's `name: ` prefix, as `bgrep` and `bfzf` print it.
pub fn bad_utf8_prefixed(name: &str, arg: u64, at: u64, byte: u8) -> Str {
    rt::text(&[&name, &": ", &bad_utf8(arg, at, byte)])
}

/// The prefixed sentence as a tool writes it to stderr: one line, newline included.
pub fn bad_utf8_line_prefixed(name: &str, arg: u64, at: u64, byte: u8) -> Str {
    rt::text(&[&bad_utf8_prefixed(name, arg, at, byte), &"\n"])
}

/// Asserts `msg` names non-UTF-8 argument `arg` and never echoes U+FFFD, for parsers that wrap
/// the canonical sentence in their own prefix or suffix.
pub fn assert_bad_utf8_named(msg: &str, arg: u64) {
    assert!(msg.contains(&*rt::text(&[&"argument ", &arg, &" is not valid UTF-8"])));
    assert!(!msg.contains("\u{FFFD}"));
}

/// Seeds a raw-byte path with `raw_body` and its lossy `U+FFFD` sibling with `fffd_body`, so a
/// caller can prove the tool read or wrote only the raw path.
pub fn seed_sibling(
    raw_path: &Bytes,
    raw_body: &[u8],
    fffd_path: &str,
    fffd_body: &[u8],
) -> Result<(), IoError> {
    rt::sys::fs::write_atomic_os(&rt::OsPath::from_bytes(raw_path), raw_body)?;
    rt::sys::fs::write_atomic_os(&rt::OsPath::from_str(fffd_path), fffd_body)
}
