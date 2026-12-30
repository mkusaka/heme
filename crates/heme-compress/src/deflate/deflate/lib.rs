//! `pkg/deflate/deflate/lib.blood`.
use super::*;

pub const DEFAULT_MAX_OUT: u64 = 67_108_864;

pub const DEFAULT_MAX_BLOCKS: u64 = 1_000_000;

/// RFC 1951's maximum backward distance and the encoder's LZ77 window.
pub const WINDOW: u64 = 32_768;

/// Input bytes per encoder block. Small enough that a stored 16-bit length always fits and that
/// a block's dynamic Huffman header pays for itself, large enough to keep the header rare.
pub const BLOCK: u64 = 32_768;

/// Hash-chain entries walked per position while looking for a match.
pub const CHAIN: u64 = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Malformed,
    Truncated,
    OutputTooLarge,
    ChecksumMismatch,
    BlockLimit,
    UnsupportedDictionary,
}
rt::shown_piece!(Error);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Malformed => f.write_str("Error.Malformed"),
            Error::Truncated => f.write_str("Error.Truncated"),
            Error::OutputTooLarge => f.write_str("Error.OutputTooLarge"),
            Error::ChecksumMismatch => f.write_str("Error.ChecksumMismatch"),
            Error::BlockLimit => f.write_str("Error.BlockLimit"),
            Error::UnsupportedDictionary => f.write_str("Error.UnsupportedDictionary"),
        }
    }
}

/// `max_out` is a hard bound on the decoded bytes (`0` admits only an empty
/// result). `size_hint` is the first allocation for a stream whose size no
/// header declares: a guess only, clamped to `max_out` and never trusted as a
/// bound, so a crafted claim cannot become an allocation past the cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub max_out: u64,
    pub max_blocks: u64,
    pub size_hint: u64,
}
rt::shown_piece!(Options);
impl std::fmt::Display for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Options {{ max_out: {}, max_blocks: {}, size_hint: {} }}",
            self.max_out, self.max_blocks, self.size_hint
        )
    }
}

impl Options {
    pub fn default() -> Options {
        Options {
            max_out: DEFAULT_MAX_OUT,
            max_blocks: DEFAULT_MAX_BLOCKS,
            size_hint: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Inflated {
    pub bytes: Vec<u8>,
    pub consumed: u64,
}

/// LSB-first bit reader state shared by `deflate` and `gzip`.
/// `at` is the byte cursor in the current input slice; `buffer` holds `count` prefetched bits
/// so streaming callers can resume across chunk boundaries or save and restore `Bits`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bits {
    pub at: u64,
    pub buffer: u64,
    pub count: u64,
}
rt::shown_piece!(Bits);
impl std::fmt::Display for Bits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Bits {{ at: {}, buffer: {}, count: {} }}",
            self.at, self.buffer, self.count
        )
    }
}

impl Bits {
    /// Returns a zeroed bit reader at byte offset 0 with no prefetched bits.
    pub fn empty() -> Bits {
        Bits {
            at: 0,
            buffer: 0,
            count: 0,
        }
    }
}

/// Decode at most `options.max_out` bytes of a raw RFC 1951 stream onto the end of `out`, reusing
/// `scratch`'s compact Huffman buffers and distinguishing stream completion, reached prefix, and
/// truncated input (see [[InflatePrefix]]). Trailing bytes after a complete stream are ignored.
/// A backward match never reaches bytes already in `out`. On error (`Error`), `out` keeps its prior
/// contents.
pub fn inflate_prefix_with_scratch_into(
    input: &[u8],
    options: Options,
    max_window: u64,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<InflatePrefix, Error> {
    let base: u64 = out.len() as u64;
    let end_1__ = 'defer_1: {
        let (status, _) = match inflate_prefix_body_into(
            input,
            options,
            max_window,
            false,
            &mut scratch.lit_code.sorted,
            &mut scratch.dist_code.sorted,
            &mut scratch.lengths,
            out,
            base,
        ) {
            Ok(v) => v,
            Err(e) => break 'defer_1 Err(e),
        };
        out.truncate((base + prefix_written(status)) as usize);
        Ok(status)
    };
    if end_1__.is_err() {
        out.truncate(base as usize);
    }
    end_1__
}

/// Decode at most `options.max_out` bytes of a raw RFC 1951 stream onto the end of `out` without a
/// caller-owned scratch workspace (see [[inflate_prefix_with_scratch_into]] and [[InflatePrefix]]).
pub fn inflate_prefix_into(
    input: &[u8],
    options: Options,
    max_window: u64,
    out: &mut Vec<u8>,
) -> Result<InflatePrefix, Error> {
    let mut lit_sorted = [0u16; 288];
    let mut dist_sorted = [0u16; 32];
    let mut lengths = [0u8; 328];
    let base: u64 = out.len() as u64;
    let end_2__ = 'defer_2: {
        let (status, _) = match inflate_prefix_body_into(
            input,
            options,
            max_window,
            false,
            &mut lit_sorted,
            &mut dist_sorted,
            &mut lengths,
            out,
            base,
        ) {
            Ok(v) => v,
            Err(e) => break 'defer_2 Err(e),
        };
        out.truncate((base + prefix_written(status)) as usize);
        Ok(status)
    };
    if end_2__.is_err() {
        out.truncate(base as usize);
    }
    end_2__
}

/// Decode one raw RFC 1951 stream that may be followed by other bytes onto the end of `out`,
/// reusing `scratch`'s decode tables. On failure `out` keeps its prior contents.
pub fn inflate_consumed_with_scratch_into(
    input: &[u8],
    options: Options,
    max_window: u64,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<InflatedInto, Error> {
    let base: u64 = out.len() as u64;
    let end_3__ = 'defer_3: {
        let (written, consumed, _) = match inflate_body_scratch_into(
            input,
            options,
            max_window,
            Size::Bounded,
            false,
            scratch,
            out,
            base,
        ) {
            Ok(v) => v,
            Err(e) => break 'defer_3 Err(e),
        };
        out.truncate((base + written) as usize);
        Ok(InflatedInto { written, consumed })
    };
    if end_3__.is_err() {
        out.truncate(base as usize);
    }
    end_3__
}

/// Decode one raw RFC 1951 stream that may be followed by other bytes onto the end of `out`.
/// `consumed` is the offset just past its final block, and `options.max_out` bounds only the bytes
/// this call appends (`0` admits only an empty result). A backward match never reaches bytes
/// already in `out`. On failure `out` keeps its prior contents.
pub fn inflate_consumed_into(
    input: &[u8],
    options: Options,
    max_window: u64,
    out: &mut Vec<u8>,
) -> Result<InflatedInto, Error> {
    let base: u64 = out.len() as u64;
    let end_4__ = 'defer_4: {
        let (written, consumed, _) =
            match inflate_body_into(input, options, max_window, Size::Bounded, false, out, base) {
                Ok(v) => v,
                Err(e) => break 'defer_4 Err(e),
            };
        out.truncate((base + written) as usize);
        Ok(InflatedInto { written, consumed })
    };
    if end_4__.is_err() {
        out.truncate(base as usize);
    }
    end_4__
}

/// Decode one raw RFC 1951 stream that may be followed by other bytes (a gzip
/// trailer, the next zip entry). `consumed` is the offset just past its final
/// block. `options.max_out` bounds the output exactly; see [[Options]].
pub fn inflate_consumed(
    input: &[u8],
    options: Options,
    max_window: u64,
) -> Result<Inflated, Error> {
    let mut bytes: Vec<u8> = Vec::new();
    let res = inflate_consumed_into(input, options, max_window, &mut bytes)?;
    Ok(Inflated {
        bytes,
        consumed: res.consumed,
    })
}

/// Decode one raw RFC 1951 stream onto the end of `out` using a reusable `scratch`, returning the
/// bytes appended; trailing bytes are ignored. On failure `out` keeps its prior contents.
pub fn inflate_with_scratch_into(
    input: &[u8],
    options: Options,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    Ok(inflate_consumed_with_scratch_into(input, options, WINDOW, scratch, out)?.written)
}

/// Decode one raw RFC 1951 stream onto the end of `out` and return the bytes appended; trailing
/// bytes are ignored. `options.max_out` bounds only the bytes this call appends (`0` admits only
/// an empty result). A backward match never reaches bytes already in `out`. On failure `out`
/// keeps its prior contents.
pub fn inflate_into(input: &[u8], options: Options, out: &mut Vec<u8>) -> Result<u64, Error> {
    Ok(inflate_consumed_into(input, options, WINDOW, out)?.written)
}

/// Decode one raw RFC 1951 stream under `options`; trailing bytes are ignored.
pub fn inflate(input: &[u8], options: Options) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    let _ = inflate_into(input, options, &mut out)?;
    Ok(out)
}

/// No header names a raw stream's size, so the first allocation guesses what
/// an archive member usually expands to (about four to one, plus a page) and
/// grows by doubling past it.
pub(crate) fn raw_size_hint(input: &[u8], max_out: u64) -> u64 {
    if input.is_empty() {
        return 0;
    }
    let guess = if input.len() > 1_000_000_000_000 {
        DEFAULT_MAX_OUT
    } else {
        input.len() as u64 * 4 + 4_096
    };
    guess.min(DEFAULT_MAX_OUT).min(max_out)
}

/// Decode a raw RFC 1951 stream (a zip entry, a gzip member body) under a hard
/// `max_out` byte cap with no artificial block-count cap (each DEFLATE block
/// consumes at least 10 input bits). `0` permits no output at all; an uncapped
/// caller passes `std.u64.MAX`. The caller still owns whatever integrity check
/// its container defines.
pub fn inflate_raw(input: &[u8], max_out: u64) -> Result<Vec<u8>, Error> {
    inflate(
        input,
        Options {
            max_out,
            max_blocks: u64::MAX,
            size_hint: raw_size_hint(input, max_out),
        },
    )
}

/// RFC 1950 Adler-32. Processes 128 bytes per iteration (two 64-byte steps, plus an optional
/// 64-byte remainder) in 5504-byte chunks (`86 * 64 <= NMAX = 5552`), deferring horizontal
/// reductions and position-weighted `madd` products to the chunk boundary in `adler32_from`.
/// Over 86 64-byte blocks of `0xff`: each `i16x16` lane holds at most `86 * 255 = 21,930 <= 32,767`,
/// `255 * 5504 * 5505 / 2 = 3,863,188,800`, and with starting `a, b <= 65,520`,
/// `b <= 65,520 * 5505 + 3,863,188,800 = 4,223,876,400 < std.u32.MAX`.
pub fn adler32(bytes: &[u8]) -> u32 {
    adler32_from(1, bytes)
}

/// Continues an RFC 1950 Adler-32 checksum: `adler32_from(adler32(a), b) == adler32(a ++ b)`.
pub fn adler32_from(adler: u32, bytes: &[u8]) -> u32 {
    let w0 = I16x16::from_array([
        64, 63, 62, 61, 60, 59, 58, 57, 56, 55, 54, 53, 52, 51, 50, 49,
    ]);
    let w1 = I16x16::from_array([
        48, 47, 46, 45, 44, 43, 42, 41, 40, 39, 38, 37, 36, 35, 34, 33,
    ]);
    let w2 = I16x16::from_array([
        32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17,
    ]);
    let w3 = I16x16::from_array([16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
    let ones = I16x16::splat(1);
    let mut a: u32 = (adler & 0xffff) % 65521;
    let mut b: u32 = (adler >> 16) % 65521;
    let n = bytes.len() as u64;
    let mut at: u64 = 0;
    while at < n {
        let rem = n.wrapping_sub(at);
        // 5504 = 43 * 128 <= RFC 1950 NMAX (5552): keeps `s0..s3` in i16 (<= 21,930) and `b` in u32.
        let take = if rem > 5504 { 5504u64 } else { rem };
        let end = at.wrapping_add(take);
        let chunk = &bytes[at as usize..end as usize];
        let mut s0 = I16x16::splat(0);
        let mut s1 = s0;
        let mut s2 = s0;
        let mut s3 = s0;
        let mut v_prior = I32x8::splat(0);
        let mut v_cum = v_prior;
        let mut p: u64 = 0;
        if take >= 128 {
            let vlim = take.wrapping_sub(128);
            while p <= vlim {
                let w0_: &[_; 64] = rt::window(chunk, p);
                let v0 = I16x16::widen(U8x16::load(w0_, 0));
                let v1 = I16x16::widen(U8x16::load(w0_, 16));
                let v2 = I16x16::widen(U8x16::load(w0_, 32));
                let v3 = I16x16::widen(U8x16::load(w0_, 48));
                v_prior += v_cum;
                v_cum += ((v0 + v1) + (v2 + v3)).madd(ones);
                s0 += v0;
                s1 += v1;
                s2 += v2;
                s3 += v3;
                let w1_: &[_; 64] = rt::window(chunk, p.wrapping_add(64));
                let u0 = I16x16::widen(U8x16::load(w1_, 0));
                let u1 = I16x16::widen(U8x16::load(w1_, 16));
                let u2 = I16x16::widen(U8x16::load(w1_, 32));
                let u3 = I16x16::widen(U8x16::load(w1_, 48));
                v_prior += v_cum;
                v_cum += ((u0 + u1) + (u2 + u3)).madd(ones);
                s0 += u0;
                s1 += u1;
                s2 += u2;
                s3 += u3;
                p = p.wrapping_add(128);
            }
        }
        if take >= 64 && p <= take.wrapping_sub(64) {
            let w2_: &[_; 64] = rt::window(chunk, p);
            let v0 = I16x16::widen(U8x16::load(w2_, 0));
            let v1 = I16x16::widen(U8x16::load(w2_, 16));
            let v2 = I16x16::widen(U8x16::load(w2_, 32));
            let v3 = I16x16::widen(U8x16::load(w2_, 48));
            v_prior += v_cum;
            v_cum += ((v0 + v1) + (v2 + v3)).madd(ones);
            s0 += v0;
            s1 += v1;
            s2 += v2;
            s3 += v3;
            p = p.wrapping_add(64);
        }
        if p > 0 {
            let weighted = s0.madd(w0) + s1.madd(w1) + s2.madd(w2) + s3.madd(w3);
            b = b.wrapping_add(
                (p as u32)
                    .wrapping_mul(a)
                    .wrapping_add(weighted.reduce_add() as u32)
                    .wrapping_add(((v_prior.reduce_add() as u32) << 6)),
            );
            a = a.wrapping_add(v_cum.reduce_add() as u32);
        }
        while p < take {
            a = a.wrapping_add(chunk[p as usize] as u32);
            b = b.wrapping_add(a);
            p = p.wrapping_add(1);
        }
        a %= 65521;
        b %= 65521;
        at = end;
    }
    (b << 16) | a
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TrailerMode {
    Exact,
    AllowTrailing,
}

#[inline]
pub(crate) fn parse_zlib_header(
    input: &[u8],
    options: Options,
    size: Size,
    mode: TrailerMode,
) -> Result<(u64, Options), Error> {
    if input.len() < 2 {
        return Err(Error::Truncated);
    }
    let cmf = input[0] as u32;
    let flg = input[1] as u32;
    if cmf & 15 != 8 || cmf >> 4 > 7 || (cmf * 256 + flg) % 31 != 0 {
        return Err(Error::Malformed);
    }
    if flg & 0x20 != 0 {
        return Err(Error::UnsupportedDictionary);
    }
    // Even a 258-byte match consumes at least one length and one distance bit.
    if matches!(size, Size::Exact) && options.max_out / (258 * 4) > input.len() as u64 {
        return Err(Error::Malformed);
    }
    let window = 1u64 << ((cmf >> 4) + 8);
    let opts = if matches!(size, Size::Bounded)
        && matches!(mode, TrailerMode::Exact)
        && options.size_hint == 0
    {
        let scaled = if input.len() as u64 > DEFAULT_MAX_OUT {
            DEFAULT_MAX_OUT
        } else {
            input.len() as u64 * 5
        };
        let hint = options.max_out.min(scaled.max(256));
        Options {
            max_out: options.max_out,
            max_blocks: options.max_blocks,
            size_hint: hint,
        }
    } else {
        options
    };
    Ok((window, opts))
}

#[inline]
pub(crate) fn check_zlib_trailer(
    input: &[u8],
    consumed: u64,
    got_adler: u32,
    mode: TrailerMode,
) -> Result<u64, Error> {
    if input.len() < 2 || consumed > input.len() as u64 - 2 {
        return Err(Error::Truncated);
    }
    let trailer = 2 + consumed;
    let rem = input.len() as u64 - trailer;
    if rem < 4 {
        return Err(Error::Truncated);
    }
    if matches!(mode, TrailerMode::Exact) && rem != 4 {
        return Err(Error::Malformed);
    }
    if got_adler != load_u32_le(input, trailer).swap_bytes() {
        return Err(Error::ChecksumMismatch);
    }
    Ok(trailer + 4)
}

#[inline]
pub(crate) fn inflate_zlib_with(
    input: &[u8],
    options: Options,
    size: Size,
    mode: TrailerMode,
    out: &mut Vec<u8>,
    decode: impl FnOnce(&[u8], Options, u64, &mut Vec<u8>, u64) -> Result<(u64, u64, u32), Error>,
) -> Result<InflatedInto, Error> {
    let (window, opts) = parse_zlib_header(input, options, size, mode)?;
    let base: u64 = out.len() as u64;
    let end_8__ = 'defer_8: {
        let (written, body_consumed, got_adler) =
            match decode(&input[2..input.len()], opts, window, out, base) {
                Ok(v) => v,
                Err(e) => break 'defer_8 Err(e),
            };
        let consumed = match check_zlib_trailer(input, body_consumed, got_adler, mode) {
            Ok(v) => v,
            Err(e) => break 'defer_8 Err(e),
        };
        out.truncate((base + written) as usize);
        Ok(InflatedInto { written, consumed })
    };
    if end_8__.is_err() {
        out.truncate(base as usize);
    }
    end_8__
}

/// One RFC 1950 stream, including its header, window and exact trailer, appended onto `out`.
pub(crate) fn zlib_into(
    input: &[u8],
    options: Options,
    size: Size,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    Ok(inflate_zlib_with(
        input,
        options,
        size,
        TrailerMode::Exact,
        out,
        |body, opts, window, dst, base| match 'try_9: {
            Ok(Ok(
                match inflate_body_into(body, opts, window, size, true, dst, base) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        },
    )?
    .written)
}

/// Decode one RFC 1950 zlib stream that may be followed by other bytes (such as concatenated
/// packfile entries) onto the end of `out` using a reusable `scratch`. Verifies the 2-byte header
/// and 4-byte Adler-32 trailer over only the bytes newly appended, and returns the decoded length
/// and total framed input length (`2 + body + 4`). On failure `out` keeps its prior contents.
pub fn inflate_zlib_consumed_with_scratch_into(
    input: &[u8],
    options: Options,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<InflatedInto, Error> {
    inflate_zlib_with(
        input,
        options,
        Size::Bounded,
        TrailerMode::AllowTrailing,
        out,
        |body, opts, window, dst, base| match 'try_10: {
            Ok(Ok(
                match inflate_body_scratch_into(
                    body,
                    opts,
                    window,
                    Size::Bounded,
                    true,
                    scratch,
                    dst,
                    base,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        },
    )
}

/// Decode one RFC 1950 zlib stream that may be followed by other bytes onto the end of `out`,
/// returning the decoded length and total framed input length (`2 + body + 4`). On failure `out`
/// keeps its prior contents.
pub fn inflate_zlib_consumed_into(
    input: &[u8],
    options: Options,
    out: &mut Vec<u8>,
) -> Result<InflatedInto, Error> {
    inflate_zlib_with(
        input,
        options,
        Size::Bounded,
        TrailerMode::AllowTrailing,
        out,
        |body, opts, window, dst, base| match 'try_11: {
            Ok(Ok(
                match inflate_body_into(body, opts, window, Size::Bounded, true, dst, base) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        },
    )
}

/// Decode one RFC 1950 zlib stream onto the end of `out` using a reusable `scratch`, returning
/// the bytes appended. On failure `out` keeps its prior contents.
pub fn inflate_zlib_with_scratch_into(
    input: &[u8],
    options: Options,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    Ok(inflate_zlib_with(
        input,
        options,
        Size::Bounded,
        TrailerMode::Exact,
        out,
        |body, opts, window, dst, base| match 'try_12: {
            Ok(Ok(
                match inflate_body_scratch_into(
                    body,
                    opts,
                    window,
                    Size::Bounded,
                    true,
                    scratch,
                    dst,
                    base,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        },
    )?
    .written)
}

#[inline]
pub(crate) fn inflate_zlib_prefix_with(
    input: &[u8],
    options: Options,
    out: &mut Vec<u8>,
    decode: impl FnOnce(&[u8], Options, u64, &mut Vec<u8>, u64) -> Result<(InflatePrefix, u32), Error>,
) -> Result<InflatePrefix, Error> {
    let (window, opts) =
        match parse_zlib_header(input, options, Size::Bounded, TrailerMode::AllowTrailing) {
            Ok(v) => v,
            Err(Error::Truncated) => {
                return Ok(InflatePrefix::NeedInput {
                    written: 0,
                    consumed: 0,
                });
            }
            Err(e) => return Err(e),
        };
    let base: u64 = out.len() as u64;
    let end_13__ = 'defer_13: {
        let (status, got_adler) = match decode(&input[2..input.len()], opts, window, out, base) {
            Ok(v) => v,
            Err(e) => break 'defer_13 Err(e),
        };
        match status {
            InflatePrefix::Complete { written, consumed } => {
                let total = match check_zlib_trailer(
                    input,
                    consumed,
                    got_adler,
                    TrailerMode::AllowTrailing,
                ) {
                    Ok(v) => v,
                    Err(Error::Truncated) => {
                        out.truncate((base + written) as usize);
                        break 'defer_13 Ok(InflatePrefix::NeedInput {
                            written,
                            consumed: 2 + consumed,
                        });
                    }
                    Err(e) => break 'defer_13 Err(e),
                };
                out.truncate((base + written) as usize);
                Ok(InflatePrefix::Complete {
                    written,
                    consumed: total,
                })
            }
            InflatePrefix::PrefixReached { written, consumed } => {
                out.truncate((base + written) as usize);
                Ok(InflatePrefix::PrefixReached {
                    written,
                    consumed: 2 + consumed,
                })
            }
            InflatePrefix::NeedInput { written, consumed } => {
                out.truncate((base + written) as usize);
                Ok(InflatePrefix::NeedInput {
                    written,
                    consumed: 2 + consumed,
                })
            }
        }
    };
    if end_13__.is_err() {
        out.truncate(base as usize);
    }
    end_13__
}

/// Decode at most `options.max_out` bytes of an RFC 1950 zlib stream onto the end of `out` using a
/// reusable `scratch` (see [[InflatePrefix]]). Verifies the 4-byte Adler-32 trailer over the newly
/// appended bytes only when the stream reaches `Complete` (a missing or partial trailer after final
/// end-of-block returns `NeedInput`, and a mismatch fails `Error.ChecksumMismatch`). Because the
/// full stream is not inflated on `PrefixReached`, Adler-32 is not verified on `PrefixReached`.
/// Trailing bytes after a complete stream's trailer are ignored. On error, `out` keeps its prior
/// contents.
pub fn inflate_zlib_prefix_with_scratch_into(
    input: &[u8],
    options: Options,
    scratch: &mut InflateScratch,
    out: &mut Vec<u8>,
) -> Result<InflatePrefix, Error> {
    inflate_zlib_prefix_with(
        input,
        options,
        out,
        |body, opts, window, dst, base| match 'try_14: {
            Ok(Ok(
                match inflate_prefix_body_into(
                    body,
                    opts,
                    window,
                    true,
                    &mut scratch.lit_code.sorted,
                    &mut scratch.dist_code.sorted,
                    &mut scratch.lengths,
                    dst,
                    base,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        },
    )
}

/// Decode at most `options.max_out` bytes of an RFC 1950 zlib stream onto the end of `out` without
/// a caller-owned scratch workspace (see [[inflate_zlib_prefix_with_scratch_into]] and
/// [[InflatePrefix]]).
pub fn inflate_zlib_prefix_into(
    input: &[u8],
    options: Options,
    out: &mut Vec<u8>,
) -> Result<InflatePrefix, Error> {
    let mut lit_sorted = [0u16; 288];
    let mut dist_sorted = [0u16; 32];
    let mut lengths = [0u8; 328];
    inflate_zlib_prefix_with(
        input,
        options,
        out,
        |body, opts, window, dst, base| match 'try_15: {
            Ok(Ok(
                match inflate_prefix_body_into(
                    body,
                    opts,
                    window,
                    true,
                    &mut lit_sorted,
                    &mut dist_sorted,
                    &mut lengths,
                    dst,
                    base,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        },
    )
}

/// Decode one RFC 1950 zlib stream onto the end of `out` and return the bytes appended.
/// `options.max_out` bounds only the bytes this call appends (`0` admits only an empty result).
/// A backward match never reaches bytes already in `out`. On failure `out` keeps its prior contents.
pub fn inflate_zlib_into(input: &[u8], options: Options, out: &mut Vec<u8>) -> Result<u64, Error> {
    zlib_into(input, options, Size::Bounded, out)
}

/// Decode one RFC 1950 zlib stream; `options.max_out` bounds the output exactly. HTTP's
/// `Content-Encoding: deflate` is this format.
pub fn inflate_zlib(input: &[u8], options: Options) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    let _ = inflate_zlib_into(input, options, &mut out)?;
    Ok(out)
}

/// Inflate one zlib stream into a single allocation of `expected` bytes.
/// The caller must first budget this size independently of the stream. Fewer bytes fail
/// `Malformed`, and more fail `OutputTooLarge`.
pub fn inflate_into_exact(input: &[u8], expected: u64, max_blocks: u64) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    let _ = zlib_into(
        input,
        Options {
            max_out: expected,
            max_blocks,
            size_hint: 0,
        },
        Size::Exact,
        &mut out,
    )?;
    Ok(out)
}

// --------------------- public entry points ---------------------
/// Exact number of RFC 1951 stored blocks (at most 65,535 bytes each; one empty final block
/// when `n == 0`) emitted for `n` input bytes at level `0`.
pub fn stored_block_count(n: u64) -> u64 {
    if n == 0 { 1 } else { (n - 1) / MAX_STORED + 1 }
}

pub(crate) fn deflate_level_inner(input: &[u8], level: u8, sc: &mut EncScratch, out: &mut Vec<u8>) {
    let n: u64 = input.len() as u64;
    let mut w: BitWriter = BitWriter::new();
    if level == 0 {
        let chunks: u64 = stored_block_count(n);
        rt::vec_::reserve_u8(out, n + chunks * 5);
        emit_stored_multi(&mut w, out, input, 0, n, true);
        flush_bits(&mut w, out);
        return;
    }
    if n < 4 {
        rt::vec_::reserve_u8(out, n + 2);
        emit_tiny_fixed_literals(&mut w, out, input);
        flush_bits(&mut w, out);
        return;
    }
    rt::vec_::reserve_u8(out, n / 2 + 64);
    if n <= 256 {
        deflate_small_256(&mut w, out, input);
        flush_bits(&mut w, out);
        return;
    }
    if n <= 1_024 {
        deflate_small_1024(&mut w, out, input);
        flush_bits(&mut w, out);
        return;
    }
    let lv: u8 = if level > 9 { 9 } else { level };
    if lv <= 2 {
        deflate_one_table(&mut w, out, input, lv, sc);
    } else if lv == 3 {
        deflate_two_tables(&mut w, out, input, sc);
    } else if lv <= 5 {
        let depth: u64 = if lv == 4 { 1 } else { 3 };
        let apart: u64 = if lv == 4 { 2_048 } else { 1_024 };
        deflate_lazy(&mut w, out, input, depth, apart, sc);
    } else {
        deflate_planned(&mut w, out, input, lv, sc);
    }
    flush_bits(&mut w, out);
}

/// Appends a raw RFC 1951 stream for `input` to `out` at compression `level` using reusable
/// `scratch` buffers and returns the bytes written. Warm calls perform zero heap allocations once
/// `scratch` and `out` fit, including `+24` bytes of spare `out` capacity beyond the worst-case
/// emitted block payload while `out.items.len() < 262_144` (and `+65_568` bytes, i.e.
/// `raw_need + 65_544`, once `out.items.len() >= 262_144`) used by `emit_tokens_packed` for
/// overlapping 64-bit stores. Inputs under
/// 4 bytes emit a fixed literal block; inputs of `4..=1,024` bytes share stack-only LZ77 tiers
/// across all levels `1..=9`. Output is byte-identical to one-shot `deflate_level_into` across
/// all levels and input sizes. Levels above `9` clamp to `9`.
pub fn deflate_level_with_scratch_into(
    input: &[u8],
    level: u8,
    scratch: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let base: u64 = out.len() as u64;
    deflate_level_inner(input, level, &mut scratch.sc, out);
    out.len() as u64 - base
}

/// Appends a raw RFC 1951 stream for `input` to `out` at the default level (`6`) using reusable
/// `scratch` buffers and returns the bytes written. Warm calls perform zero heap allocations once
/// `scratch` and `out` fit, including `+24` bytes of spare `out` capacity beyond the worst-case
/// emitted block payload while `out.items.len() < 262_144` (and `+65_568` bytes, i.e.
/// `raw_need + 65_544`, once `out.items.len() >= 262_144`) used by `emit_tokens_packed`.
pub fn deflate_with_scratch_into(
    input: &[u8],
    scratch: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    deflate_level_with_scratch_into(input, 6, scratch, out)
}

pub(crate) fn deflate_zlib_level_inner(
    input: &[u8],
    level: u8,
    sc: &mut EncScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let base: u64 = out.len() as u64;
    let cap: u64 = if level == 0 {
        input.len() as u64 + stored_block_count(input.len() as u64) * 5 + 6
    } else {
        input.len() as u64 / 2 + 70
    };
    rt::vec_::reserve_u8(out, cap);
    out.push(0x78);
    let flg: u8 = if level <= 1 {
        0x01
    } else if level <= 5 {
        0x5e
    } else if level == 6 {
        0x9c
    } else {
        0xda
    };
    out.push(flg);
    deflate_level_inner(input, level, sc, out);
    let adler: u32 = adler32(input);
    out.push((adler >> 24) as u8);
    out.push(((adler >> 16) & 0xff) as u8);
    out.push(((adler >> 8) & 0xff) as u8);
    out.push((adler & 0xff) as u8);
    out.len() as u64 - base
}

/// Appends an RFC 1950 zlib stream for `input` to `out` at compression `level` using reusable
/// `scratch` buffers and returns the bytes written. Warm calls perform zero heap allocations once
/// `scratch` and `out` fit, including `+24` bytes of spare `out` capacity beyond the worst-case
/// emitted block payload while `out.items.len() < 262_144` (and `+65_568` bytes, i.e.
/// `raw_need + 65_544`, once `out.items.len() >= 262_144`) used by `emit_tokens_packed`. Output is
/// byte-identical to one-shot
/// `deflate_zlib_level_into` across all levels and input sizes. Levels above `9` clamp to `9`.
pub fn deflate_zlib_level_with_scratch_into(
    input: &[u8],
    level: u8,
    scratch: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    deflate_zlib_level_inner(input, level, &mut scratch.sc, out)
}

/// Appends a raw RFC 1951 stream for `input` directly into `out` at compression `level`.
/// `0` emits stored (uncompressed) blocks of at most 65,535 bytes; `1..=2` use single-table
/// fast hashing; `3` uses dual-table hashing; `4..=5` use dual-link lazy matching; `6` (default)
/// through `9` use 4 KiB backward-DP parsing with greedy block splitting. Inputs under 4 bytes
/// emit a fixed literal block; inputs of `4..=1,024` bytes share stack-only LZ77 tiers across all
/// levels `1..=9`. Levels above `9` are clamped to `9`.
pub fn deflate_level_into(input: &[u8], level: u8, out: &mut Vec<u8>) {
    let mut sc: EncScratch = enc_scratch_new();
    deflate_level_inner(input, level, &mut sc, out);
}

/// Raw RFC 1951 stream for `input` at compression `level` (`0..=9`; higher values clamp to `9`).
pub fn deflate_level(input: &[u8], level: u8) -> Vec<u8> {
    let cap: u64 = if level == 0 {
        input.len() as u64 + stored_block_count(input.len() as u64) * 5
    } else {
        input.len() as u64 / 2 + 64
    };
    let mut out: Vec<u8> = Vec::<u8>::with_capacity(cap as usize);
    deflate_level_into(input, level, &mut out);
    out
}

/// Appends a raw RFC 1951 stream for `input` directly into `out` at the default level (`6`).
pub fn deflate_into(input: &[u8], out: &mut Vec<u8>) {
    deflate_level_into(input, 6, out);
}

/// Raw RFC 1951 stream at the default level (`6`).
pub fn deflate(input: &[u8]) -> Vec<u8> {
    deflate_level(input, 6)
}

/// Appends an RFC 1950 zlib stream for `input` onto `out` at compression `level` (CMF/FLG for a
/// 32 KiB window with no preset dictionary, raw DEFLATE body, and big-endian Adler-32) and returns
/// the bytes written. Levels above `9` are clamped to `9`.
pub fn deflate_zlib_level_into(input: &[u8], level: u8, out: &mut Vec<u8>) -> u64 {
    let mut sc: EncScratch = enc_scratch_new();
    deflate_zlib_level_inner(input, level, &mut sc, out)
}

/// RFC 1950 zlib stream around `deflate_level` (`0..=9`; higher values clamp to `9`).
pub fn deflate_zlib_level(input: &[u8], level: u8) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let _ = deflate_zlib_level_into(input, level, &mut out);
    out
}

/// Appends an RFC 1950 zlib stream for `input` onto `out` at the default level (`6`) and returns
/// the bytes written.
pub fn deflate_zlib_into(input: &[u8], out: &mut Vec<u8>) -> u64 {
    deflate_zlib_level_into(input, 6, out)
}

/// RFC 1950 zlib stream around `deflate` at the default level (`6`).
pub fn deflate_zlib(input: &[u8]) -> Vec<u8> {
    deflate_zlib_level(input, 6)
}
