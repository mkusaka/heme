//! Translated from `std.io`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/io.blood
/// The bytes a reader pre-allocates for its buffer unless [[std.io.Options]] say otherwise: 8 KiB.
#[cfg(test)]
pub const DEFAULT_BUFFER_BYTES: u64 = 8_192;

// std/io.blood
/// The largest line body a reader accepts unless [[std.io.Options]] say otherwise: 1 MiB, not
/// counting `\n` or the `\r` immediately before it.
#[cfg(test)]
pub const DEFAULT_MAX_LINE_BYTES: u64 = 1_048_576;

// std/io.blood
/// Initializes a `LineBuf` with pre-allocated capacity capped to one bounded line.
#[cfg(test)]
pub(crate) fn line_buf_new(opts: rt::io::Options) -> LineBuf {
    LineBuf {
        buf: Bytes::with_capacity(rt::io::buffer_cap(opts) as usize),
        start: 0,
        scan: 0,
        eof: false,
        failed: false,
        line: 1,
        opts,
    }
}

// std/io.blood
/// Single-pass scan for the next complete line in `b`: uses `find_byte` once from `b.scan` and
/// derives `(from, end)` directly from the found `\n` (or EOF) without re-scanning from `start`.
/// Enforces `max_line_bytes` both before refill (preventing unbounded growth on newline-free
/// streams) and on the extracted line body.
#[cfg(test)]
pub(crate) fn scan_step(b: &mut LineBuf) -> Result<rt::io::Step, TooLong> {
    if b.failed {
        return Err(TooLong {
            max: b.opts.max_line_bytes,
        });
    }
    let len: u64 = b.buf.len() as u64;
    let from: u64 = b.start;
    let pending: u64 = len - from;
    if pending > 0 {
        let nl: u64 = rt::bytes::find_byte(&b.buf, b.scan, len, b'\n');
        if nl < len {
            let end: u64 = if nl > from && (&b.buf)[(nl - 1) as usize] == b'\r' {
                nl - 1
            } else {
                nl
            };
            if end - from > b.opts.max_line_bytes {
                rt::io::fail_closed(b)?;
            }
            let next_start: u64 = nl + 1;
            b.start = next_start;
            b.scan = next_start;
            b.line += 1;
            return Ok(rt::io::Step::Line { from, end });
        }
        b.scan = len;
    }
    if b.eof {
        if pending == 0 {
            return Ok(rt::io::Step::Eof);
        }
        let end: u64 = if len > from && (&b.buf)[(len - 1) as usize] == b'\r' {
            len - 1
        } else {
            len
        };
        if end - from > b.opts.max_line_bytes {
            rt::io::fail_closed(b)?;
        }
        b.start = len;
        b.scan = len;
        b.line += 1;
        return Ok(rt::io::Step::Line { from, end });
    }
    // With `pending` bytes and no `\n`, at most one trailing `\r` can be dropped before `\n`/EOF,
    // so `pending - 1 > max` is guaranteed overlong regardless of what arrives next.
    // With `pending` bytes and no `\n`, at most one trailing `\r` can be dropped before `\n`/EOF,
    // so `pending - 1 > max` is guaranteed overlong regardless of what arrives next.
    if pending > 1 && pending - 1 > b.opts.max_line_bytes {
        rt::io::fail_closed(b)?;
    }
    Ok(rt::io::Step::NeedFill)
}

// std/io.blood
/// The bytes a reader pre-allocates: `buffer_bytes` (the default when `0`), capped at one line's
/// body plus `\r\n` so `bounded(4)` starts at six bytes rather than a full read block.
#[cfg(test)]
pub(crate) fn buffer_cap(opts: rt::io::Options) -> u64 {
    let want: u64 = if opts.buffer_bytes == 0 {
        rt::io::DEFAULT_BUFFER_BYTES
    } else {
        opts.buffer_bytes
    };
    let room: u64 = if opts.max_line_bytes > u64::MAX - 2 {
        u64::MAX
    } else {
        opts.max_line_bytes + 2
    };
    if want < room { want } else { room }
}

// std/io.blood
/// Compacts already-consumed bytes from the front of `b.buf` before reading a new chunk.
#[cfg(test)]
pub(crate) fn compact_for_fill(b: &mut LineBuf) {
    if b.start > 0 {
        let taken: u64 = b.start;
        b.buf.drain(..taken as usize);
        b.scan -= taken;
        b.start = 0;
    }
}

// std/io.blood
/// Marks `b` failed closed, dropping its buffer so no further memory is retained or read.
#[cfg(test)]
pub(crate) fn fail_closed(b: &mut LineBuf) -> Result<(), TooLong> {
    b.failed = true;
    b.buf = Bytes::new();
    b.start = 0;
    b.scan = 0;
    Err(TooLong {
        max: b.opts.max_line_bytes,
    })
}

// std/io.blood
/// Default flush threshold for [[std.io.StdoutWriter]] (64 KiB: one typical `write(2)` and L1-friendly).
#[cfg(test)]
pub const STDOUT_BUFFER_BYTES: u64 = 65_536;

// std/io.blood
/// A reader's limits. `max_line_bytes` bounds one line's body, so a body of `max + 1` bytes fails
/// [[std.io.TooLong]] while one of exactly `max` bytes reads whole; `buffer_bytes` is the bytes
/// pre-allocated, where `0` means [[std.io.DEFAULT_BUFFER_BYTES]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub max_line_bytes: u64,
    pub buffer_bytes: u64,
}

// std/io.blood
/// Outcome of one sans-I/O scan step over `LineBuf`.
#[derive(Clone, Copy, Debug)]
pub enum Step {
    Line { from: u64, end: u64 },
    NeedFill,
    Eof,
}
