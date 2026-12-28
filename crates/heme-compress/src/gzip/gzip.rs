//! `pkg/gzip/gzip.blood`.
use super::*;

/// Aggregate output cap used when a caller names none (64 MiB, like zstd).
pub const DEFAULT_MAX_OUT: u64 = 67_108_864;

/// RFC 1951's maximum backward distance; also the history kept during streaming.
pub const WINDOW: u64 = 32_768;

/// Pending decoded bytes that stop decoding so the window can be handed to the caller. Live window
/// memory therefore stays at WINDOW + EMIT_HIGH + one match regardless of the output size.
pub const EMIT_HIGH: u64 = 65_536;

/// Bytes one Reader read asks from its descriptor.
pub const READ_CHUNK: u64 = 65_536;

/// Distance/Huffman root table width: one lookup covers every code of ten bits or fewer.
pub const ROOT_BITS: u64 = 10;

/// Why a stream was refused; std.text.show writes the variant (e.g. Error.ChecksumMismatch).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    BadMagic,
    Corrupt,
    Truncated,
    ChecksumMismatch,
    OutputTooLarge,
}
rt::shown_piece!(Error);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::BadMagic => f.write_str("Error.BadMagic"),
            Error::Corrupt => f.write_str("Error.Corrupt"),
            Error::Truncated => f.write_str("Error.Truncated"),
            Error::ChecksumMismatch => f.write_str("Error.ChecksumMismatch"),
            Error::OutputTooLarge => f.write_str("Error.OutputTooLarge"),
        }
    }
}

/// Per-stream decompression knobs. max_out is a hard bound on a stream's total decoded bytes (and
/// so refuses a zip bomb before it fills memory): `0` admits only an empty stream, and a streaming
/// caller that wants no lifetime cap passes `std.u64.MAX`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub max_out: u64,
}
rt::shown_piece!(Options);
impl std::fmt::Display for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Options {{ max_out: {} }}", self.max_out)
    }
}

impl Options {
    pub fn standard() -> Options {
        Options {
            max_out: DEFAULT_MAX_OUT,
        }
    }
}

/// The RFC 1952 header fields still to parse, then the RFC 1951 block machine and the member trailer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Magic,
    Method,
    Flags,
    Mtime,
    Xfl,
    Os,
    ExtraLen,
    Extra,
    Name,
    Comment,
    HeaderCrc,
    BlockHeader,
    StoredLen,
    StoredData,
    Compressed,
    Trailer,
}
rt::shown_piece!(Phase);
impl std::fmt::Display for Phase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Phase::Magic => f.write_str("Phase.Magic"),
            Phase::Method => f.write_str("Phase.Method"),
            Phase::Flags => f.write_str("Phase.Flags"),
            Phase::Mtime => f.write_str("Phase.Mtime"),
            Phase::Xfl => f.write_str("Phase.Xfl"),
            Phase::Os => f.write_str("Phase.Os"),
            Phase::ExtraLen => f.write_str("Phase.ExtraLen"),
            Phase::Extra => f.write_str("Phase.Extra"),
            Phase::Name => f.write_str("Phase.Name"),
            Phase::Comment => f.write_str("Phase.Comment"),
            Phase::HeaderCrc => f.write_str("Phase.HeaderCrc"),
            Phase::BlockHeader => f.write_str("Phase.BlockHeader"),
            Phase::StoredLen => f.write_str("Phase.StoredLen"),
            Phase::StoredData => f.write_str("Phase.StoredData"),
            Phase::Compressed => f.write_str("Phase.Compressed"),
            Phase::Trailer => f.write_str("Phase.Trailer"),
        }
    }
}

/// LSB-first bit reader state. at is the cursor in the chunk handed to the current push; the
/// 64-bit buffer keeps up to seven prefetched bytes alive across calls so a value split by a
/// chunk boundary resumes without rewinding. Scalars may consume part of a value's bits when they
/// run dry (the accumulator keeps them); composite units save and restore Bits instead.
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
    pub fn empty() -> Bits {
        Bits {
            at: 0,
            buffer: 0,
            count: 0,
        }
    }
}

// RFC 1951's length, distance and code-length tables live once in `deflate`, the one
// DEFLATE codec the workspace shares; this module reads them there instead of keeping a second copy.
/// Little-endian fixed prefix of a canonical 10-byte gzip header (`ID1=0x1f, ID2=0x8b, CM=8, FLG=0`).
pub(crate) const HEADER_MAGIC_PLAIN: u32 = 0x0008_8b1f;

/// Appends whole bytes to the accumulator until it holds `need` bits or the chunk runs out. A
/// word goes in at once whenever four bytes remain, which never loses a bit: the loop only runs
/// while fewer than `need <= 32` bits are held, so the shifted word always lands below bit 64.
/// The accumulator itself is 64 bits wide, so one refill carries a literal, a match's length and
/// its distance without another trip to memory.
#[inline]
pub(crate) fn refill(input: &[u8], bits: &mut Bits, need: u64) {
    while bits.count < need {
        if bits.at + 4 <= input.len() as u64 {
            bits.buffer |= (load_u32_le(input, bits.at) as u64) << bits.count;
            bits.at += 4;
            bits.count += 32;
        } else if bits.at < input.len() as u64 {
            bits.buffer |= (input[bits.at as usize] as u64) << bits.count;
            bits.at += 1;
            bits.count += 8;
        } else {
            return;
        }
    }
}

/// Reads n <= 32 bits (LSB-first), or .None when the chunk cannot supply them yet. Refill only
/// ever appends whole bytes to bits, so the bytes it took stay available to the next attempt.
#[inline]
pub(crate) fn take_bits(input: &[u8], bits: &mut Bits, n: u64) -> Option<u64> {
    if n > 32 {
        return None;
    }
    if bits.at > input.len() as u64 {
        return None;
    }
    if n > bits.count + ((input.len() as u64 - bits.at) << 3) {
        return None;
    }
    refill(input, bits, n);
    let mask: u64 = if n == 0 { 0 } else { (1u64 << n) - 1 };
    let value: u64 = bits.buffer & mask;
    bits.buffer >>= n;
    bits.count -= n;
    Some(value)
}

#[inline]
pub(crate) fn drop_bits(bits: &mut Bits, n: u64) {
    bits.buffer >>= n;
    bits.count -= n;
}

/// Drops the bits of the current partial byte (they are RFC 1951 padding).
#[inline]
pub(crate) fn align_byte(bits: &mut Bits) {
    let drop: u64 = bits.count & 7;
    bits.buffer >>= drop;
    bits.count -= drop;
}

#[inline]
pub(crate) fn header_crc(crc: u32, byte: u8) -> u32 {
    let one: [u8; 1] = [byte];
    rt::hash::crc32_from(crc, &one)
}

/// The streaming RFC 1952 decoder. Input chunks are staged in `feed` so a Huffman code or a block
/// header may straddle a chunk boundary without ever being decoded twice; output is staged in
/// `win` (history plus pending bytes) and handed over in bounded steps. Live memory is therefore a
/// fixed window plus one 64 KiB input stage, never the decoded size.
#[derive(Clone, Debug)]
pub struct Decoder {
    pub(crate) opts: Options,
    pub(crate) phase: Phase,
    pub(crate) bits: Bits,
    pub(crate) feed: Vec<u8>,
    pub(crate) have: u64,
    pub(crate) part: u64,
    pub(crate) flags: u64,
    pub(crate) hcrc: u32,
    pub(crate) extra_rem: u64,
    pub(crate) stored_rem: u64,
    pub(crate) last_block: bool,
    pub(crate) fixed_block: bool,
    pub(crate) lit: Huffman,
    pub(crate) dist: Huffman,
    pub(crate) win: Vec<u8>,
    pub(crate) win_cap: u64,
    pub(crate) win_ring: bool,
    pub(crate) win_ring_pos: u64,
    pub(crate) emitted: u64,
    pub(crate) crc_at: u64,
    pub(crate) member_crc: u32,
    pub(crate) total: u64,
    pub(crate) member_out: u64,
    pub(crate) members: u64,
    pub(crate) seen_any: bool,
    pub(crate) finished: bool,
    /// A refusal found while decoded bytes remain undelivered: subsequent calls drain remaining
    /// pending bytes under the caller's budget before surfacing it, without resuming decoding.
    pub(crate) pending_err: Option<Error>,
}

impl Decoder {
    pub fn new() -> Decoder {
        Decoder::with_options(Options {
            max_out: DEFAULT_MAX_OUT,
        })
    }
}

impl Decoder {
    /// A decoder with explicit options; its window allocates lazily on the first decoded byte.
    pub fn with_options(opts: Options) -> Decoder {
        Decoder {
            opts,
            phase: Phase::Magic,
            bits: Bits::empty(),
            feed: Vec::new(),
            have: 0,
            part: 0,
            flags: 0,
            hcrc: 0,
            extra_rem: 0,
            stored_rem: 0,
            last_block: false,
            fixed_block: false,
            lit: huffman_empty(),
            dist: huffman_empty(),
            win: Vec::new(),
            win_cap: 0,
            win_ring: false,
            win_ring_pos: 0,
            emitted: 0,
            crc_at: 0,
            member_crc: 0,
            total: 0,
            member_out: 0,
            members: 0,
            seen_any: false,
            finished: false,
            pending_err: None,
        }
    }
}

impl Decoder {
    /// Total bytes decoded so far, across every member.
    pub fn bytes_out(&self) -> u64 {
        self.total
    }
}

impl Decoder {
    /// True once the stream reached a clean end (every member checksummed, nothing left to decode).
    pub fn is_finished(&self) -> bool {
        self.finished
    }
}

impl Decoder {
    /// Compressed bytes staged inside the decoder and not yet turned into output. A streaming caller
    /// keeps this bounded by draining staged bytes before it reads another chunk.
    pub fn staged_input(&self) -> u64 {
        let len: u64 = self.feed.len() as u64;
        if self.bits.at >= len {
            0
        } else {
            len - self.bits.at
        }
    }
}

impl Decoder {
    /// Complete gzip members decoded so far.
    pub fn members(&self) -> u64 {
        self.members
    }
}

#[inline]
pub(crate) fn pending(d: &Decoder) -> u64 {
    d.win.len() as u64 - d.emitted
}

/// Hashes every decoded byte that has not reached the member CRC yet.
pub(crate) fn flush_crc(d: &mut Decoder) {
    if d.crc_at < d.win.len() as u64 {
        d.member_crc = rt::hash::crc32_from(d.member_crc, &d.win[d.crc_at as usize..d.win.len()]);
        d.crc_at = d.win.len() as u64;
    }
}

/// Emits pending window bytes (up to budget) into out, then keeps the last WINDOW bytes as history
/// once everything pending has been handed over.
pub(crate) fn drain(d: &mut Decoder, budget: u64, out: &mut Vec<u8>) -> u64 {
    if budget == 0 {
        return 0;
    }
    let n: u64 = pending(d).min(budget);
    if n > 0 {
        flush_crc(d);
        out.extend_from_slice(&d.win[d.emitted as usize..(d.emitted + n) as usize]);
        d.emitted += n;
    }
    if d.emitted == d.win.len() as u64 && d.win.len() as u64 >= EMIT_HIGH {
        compact(d);
    }
    n
}

/// Restores a 32 KiB circular `stored_direct` history buffer to linear `[0..WINDOW)` order.
#[cold]
pub(crate) fn linearize_win(d: &mut Decoder) {
    if !d.win_ring {
        return;
    }
    let p: u64 = d.win_ring_pos;
    d.win_ring = false;
    d.win_ring_pos = 0;
    if p == 0 || d.win.len() as u64 != WINDOW || p >= WINDOW {
        return;
    }
    buf_reserve(&mut d.win, p);
    rt::bytes::buf_copy_within(&mut d.win, WINDOW, 0, p);
    rt::bytes::buf_copy_within(&mut d.win, 0, p, WINDOW);
    d.win.truncate(WINDOW as usize);
}

pub(crate) fn compact(d: &mut Decoder) {
    if d.win_ring {
        linearize_win(d);
    }
    let len = d.win.len() as u64;
    let keep = len.min(WINDOW);
    if keep < len {
        rt::bytes::buf_copy_within(&mut d.win, 0, len - keep, keep);
        d.win.truncate(keep as usize);
    }
    d.emitted = keep;
    d.crc_at = keep;
}

/// Drops already-emitted bytes past `WINDOW` while preserving `WINDOW` history and all pending
/// bytes, keeping `d.win.len() <= WINDOW + EMIT_HIGH` without compacting on every tiny chunk.
pub(crate) fn compact_keep(d: &mut Decoder) {
    if d.win_ring {
        linearize_win(d);
    }
    if d.emitted <= WINDOW {
        return;
    }
    let drop: u64 = d.emitted - WINDOW;
    let keep: u64 = d.win.len() as u64 - drop;
    if keep > 0 {
        rt::bytes::buf_copy_within(&mut d.win, 0, drop, keep);
    }
    d.win.truncate(keep as usize);
    d.emitted = WINDOW;
    d.crc_at = if d.crc_at >= drop { d.crc_at - drop } else { 0 };
}

/// Drops feed bytes already consumed or staged inside `d.bits.buffer`.
/// Defers shifting non-empty tails until at least half the buffer is consumed (or at most
/// 4 unread bytes remain, keeping the 5-byte stored-header bridge fast path at offset 0)
/// so incremental drains stay amortized `O(N)` rather than `O(N^2)`.
pub(crate) fn compact_feed(d: &mut Decoder) {
    let consumed: u64 = d.bits.at;
    if consumed == 0 {
        return;
    }
    let len: u64 = d.feed.len() as u64;
    if consumed >= len {
        d.feed.truncate(0);
        d.bits.at = 0;
        return;
    }
    let rem: u64 = len - consumed;
    if rem > 4 && consumed < rem {
        return;
    }
    rt::bytes::buf_copy_within(&mut d.feed, 0, consumed, rem);
    d.feed.truncate(rem as usize);
    d.bits.at = 0;
}

/// Copies a backwards match of length from distance behind pos. Spans double, so every
/// `copy_within` source is already written (including the RLE case distance == 1); each copy also
/// grows the buffer's length over its write, so the window never exposes an unwritten hole.
pub(crate) fn copy_match(b: &mut Vec<u8>, pos: u64, distance: u64, length: u64) {
    if distance >= length {
        rt::bytes::buf_copy_within(b, pos, pos.wrapping_sub(distance), length);
        return;
    }
    let end: u64 = pos.wrapping_add(length);
    let src: u64 = pos.wrapping_sub(distance);
    let mut at: u64 = pos;
    let mut span: u64 = distance;
    while at < end {
        let chunk: u64 = span.min(end.wrapping_sub(at));
        rt::bytes::buf_copy_within(b, at, src, chunk);
        at = at.wrapping_add(chunk);
        if span <= 8_192 {
            span = span.wrapping_mul(2);
        }
    }
}

/// True when adding add more bytes keeps the stream at or under its lifetime cap.
#[inline]
pub(crate) fn room(d: &Decoder, add: u64) -> bool {
    if d.total > d.opts.max_out {
        return false;
    }
    add <= d.opts.max_out - d.total
}

pub(crate) fn append_match(d: &mut Decoder, distance: u64, length: u64) {
    let start = d.win.len() as u64;
    buf_reserve(&mut d.win, length);
    copy_match(&mut d.win, start, distance, length);
    d.total += length;
    d.member_out += length;
}

/// Compile-time packed `u32` fixed-Huffman tables (RFC 1951 3.2.6): 9-bit lit/len, 5-bit dist.
pub(crate) const fn build_fixed_lit_table() -> [u32; 512] {
    let mut tbl: [u32; 512] = [LIT_TAG_INVALID; 512];
    let mut next: [u32; 10] = [0, 0, 0, 0, 0, 0, 0, 0, 48, 400];
    let mut sym_next__: u64 = 0u64;
    while sym_next__ < 288 {
        let sym = sym_next__;
        sym_next__ += 1;

        let len: u64 = if sym < 144 {
            8
        } else if sym < 256 {
            9
        } else if sym < 280 {
            7
        } else {
            8
        };
        let code: u32 = next[len as usize];
        next[len as usize] = code + 1;
        let entry: u32 = pack_entry(sym as u32, len as u32, false);
        let step: u64 = 1u64 << len;
        let mut idx: u64 = crate::deflate::reverse_bits(code, len) as u64;
        while idx < 512 {
            tbl[idx as usize] = entry;
            idx += step;
        }
    }
    tbl
}

pub(crate) const fn build_fixed_dist_table() -> [u32; 32] {
    let mut tbl: [u32; 32] = [DIST_TAG_INVALID; 32];
    let mut sym_next__: u64 = 0u64;
    while sym_next__ < 32 {
        let sym = sym_next__;
        sym_next__ += 1;

        tbl[crate::deflate::reverse_bits(sym as u32, 5) as u64 as usize] =
            pack_entry(sym as u32, 5, true);
    }
    tbl
}

pub(crate) const FIXED_LIT_TABLE: [u32; 512] = build_fixed_lit_table();

pub(crate) const FIXED_DIST_TABLE: [u32; 32] = build_fixed_dist_table();

pub(crate) fn fixed_lit_slow(input: &[u8], bits: &mut Bits) -> Option<u16> {
    let mut code: u64 = 0;
    for len in 1u64..10 {
        let bit: u64 = match take_bits(input, bits, 1) {
            Some(v) => v,
            None => return None,
        };
        code = (code << 1u64) | bit;
        if len == 7 && code <= 23 {
            return Some((256 + code) as u16);
        }
        if len == 8 && code <= 199 {
            return Some(
                (if code <= 191 {
                    code - 48
                } else {
                    280 + (code - 192)
                }) as u16,
            );
        }
        if len == 9 {
            return Some((144 + (code - 400)) as u16);
        }
    }
    None
}

pub(crate) fn fixed_dist_slow(input: &[u8], bits: &mut Bits) -> Option<u16> {
    let raw: u64 = match take_bits(input, bits, 5) {
        Some(v) => v,
        None => return None,
    };
    Some(crate::deflate::reverse_bits(raw as u32, 5) as u16)
}

/// Ends the block just decoded: a last block aligns to a byte, checksums its member and moves to
/// the trailer; any other block returns to the block header.
pub(crate) fn finish_block(d: &mut Decoder) {
    d.have = 0;
    if d.last_block {
        align_byte(&mut d.bits);
        flush_crc(d);
        d.phase = Phase::Trailer;
    } else {
        d.phase = Phase::BlockHeader;
    }
}

/// Starts a member with no history: whatever the previous member left behind is dropped, so its
/// bytes can never be a back-reference target again. Bytes this member already staged for the
/// caller move to the front, and `crc_at` starts above them because they are the old member's.
pub(crate) fn reset_window(d: &mut Decoder) {
    d.win_ring = false;
    d.win_ring_pos = 0;
    let pending_n: u64 = pending(d);
    if d.emitted > 0 && pending_n > 0 {
        rt::bytes::buf_copy_within(&mut d.win, 0, d.emitted, pending_n);
    }
    d.win.truncate(pending_n as usize);
    d.emitted = 0;
    d.crc_at = pending_n;
}

pub(crate) fn begin_member(d: &mut Decoder) {
    flush_crc(d);
    reset_window(d);
    d.member_crc = 0;
    d.member_out = 0;
    d.have = 0;
    d.part = 0;
    d.flags = 0;
    d.last_block = false;
    d.phase = Phase::BlockHeader;
}

pub(crate) fn header_dispatch(d: &mut Decoder) {
    d.have = 0;
    if (d.flags & 0x04) != 0 {
        d.phase = Phase::ExtraLen;
    } else {
        header_after_extra(d);
    }
}

pub(crate) fn header_after_extra(d: &mut Decoder) {
    d.have = 0;
    if (d.flags & 0x08) != 0 {
        d.phase = Phase::Name;
    } else {
        header_after_name(d);
    }
}

pub(crate) fn header_after_name(d: &mut Decoder) {
    d.have = 0;
    if (d.flags & 0x10) != 0 {
        d.phase = Phase::Comment;
    } else {
        header_after_comment(d);
    }
}

pub(crate) fn header_after_comment(d: &mut Decoder) {
    d.have = 0;
    d.part = 0;
    if (d.flags & 0x02) != 0 {
        d.phase = Phase::HeaderCrc;
    } else {
        begin_member(d);
    }
}

pub(crate) fn pump_src(
    d: &mut Decoder,
    ext: &[u8],
    use_ext: bool,
    eof: bool,
    budget: u64,
    out: &mut Vec<u8>,
) -> Result<(bool, u64), Error> {
    let mut produced: u64 = 0;
    while true {
        produced += drain(d, budget - produced, out);
        if produced >= budget {
            return Ok((false, produced));
        }
        let more: Option<bool> = match 'try_8: {
            Ok(Some(match run_src(d, ext, use_ext, eof) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => {
                d.pending_err = Some(e);
                None
            }
        };
        match more {
            None => {
                produced += drain(d, budget - produced, out);
                if produced == 0 {
                    if let Some(e) = d.pending_err {
                        return Err(e);
                    }
                }
                return Ok((false, produced));
            }
            Some(needed) => {
                if needed {
                    produced += drain(d, budget - produced, out);
                    return Ok((produced < budget, produced));
                }
            }
        }
    }
    Err(Error::Corrupt)
}

pub(crate) fn drain_error(
    d: &mut Decoder,
    budget: u64,
    out: &mut Vec<u8>,
) -> Result<Option<u64>, Error> {
    if let Some(e) = d.pending_err {
        let drained: u64 = drain(d, budget, out);
        if drained > 0 {
            return Ok(Some(drained));
        }
        return Err(e);
    }
    Ok(None)
}

/// Copies a caller slice of raw stored-block bytes straight into `out` and CRC-32 when `d.feed`
/// and pending output are empty, keeping only the sliding `WINDOW` history in `d.win`.
pub(crate) fn stored_direct(d: &mut Decoder, src: &[u8], out: &mut Vec<u8>) {
    let n: u64 = src.len() as u64;
    if d.crc_at < d.win.len() as u64 {
        flush_crc(d);
    }
    d.member_crc = rt::hash::crc32_from(d.member_crc, src);
    out.extend_from_slice(src);
    if !(d.last_block && n == d.stored_rem) {
        if n >= WINDOW {
            d.win_ring = false;
            d.win_ring_pos = 0;
            d.win.truncate(0);
            buf_reserve(&mut d.win, WINDOW);
            rt::bytes::buf_copy(&mut d.win, 0, src, n - WINDOW, WINDOW);
            d.emitted = WINDOW;
            d.crc_at = WINDOW;
        } else if d.win_ring {
            let pos: u64 = d.win_ring_pos;
            let first: u64 = n.min(WINDOW - pos);
            rt::bytes::buf_copy(&mut d.win, pos, src, 0, first);
            if first < n {
                rt::bytes::buf_copy(&mut d.win, 0, src, first, n - first);
            }
            d.win_ring_pos = (pos + n) & (WINDOW - 1);
        } else {
            let ws: u64 = d.win.len() as u64;
            if ws + n <= WINDOW {
                buf_reserve(
                    &mut d.win,
                    if ws == 0 && d.stored_rem >= WINDOW {
                        WINDOW
                    } else {
                        n
                    },
                );
                rt::bytes::buf_copy(&mut d.win, ws, src, 0, n);
                let wl: u64 = ws + n;
                d.emitted = wl;
                d.crc_at = wl;
                if wl == WINDOW {
                    d.win_ring = true;
                    d.win_ring_pos = 0;
                }
            } else {
                if ws > WINDOW {
                    compact(d);
                }
                let cur: u64 = d.win.len() as u64;
                let tail: u64 = WINDOW - cur;
                if tail > 0 {
                    buf_reserve(&mut d.win, tail);
                    rt::bytes::buf_copy(&mut d.win, cur, src, 0, tail);
                }
                let wrap: u64 = n - tail;
                if wrap > 0 {
                    rt::bytes::buf_copy(&mut d.win, 0, src, tail, wrap);
                }
                d.win_ring = true;
                d.win_ring_pos = wrap;
                d.emitted = WINDOW;
                d.crc_at = WINDOW;
            }
        }
    }
    d.total += n;
    d.member_out += n;
    d.stored_rem -= n;
    d.bits.at = 0;
    if d.stored_rem == 0 {
        finish_block(d);
    }
}

impl Decoder {
    /// Returns (input bytes taken, output bytes appended). A successful call takes the entire
    /// chunk, even if output reaches `max_step_out`. Advance by the input count. To drain pending
    /// output without supplying more input, pass an empty chunk. Repeating a chunk adds it again.
    pub fn push_bounded(
        &mut self,
        chunk: &[u8],
        max_step_out: u64,
        out: &mut Vec<u8>,
    ) -> Result<(u64, u64), Error> {
        let budget: u64 = if max_step_out == 0 {
            u64::MAX
        } else {
            max_step_out
        };
        if let Some(drained) = drain_error(self, budget, out)? {
            return Ok((chunk.len() as u64, drained));
        }
        let mut off: u64 = 0;
        let flen: u64 = self.feed.len() as u64;
        if flen > 0
            && flen <= 4
            && self.bits.at == 0
            && self.bits.count == 0
            && pending(self) == 0
            && chunk.len() >= 5
            && matches!(self.phase, Phase::BlockHeader)
        {
            let fv = &self.feed[..];
            if (fv[0] & 6) == 0 {
                let mut hdr: [u8; 5] = [0u8; 5];
                for i in 0u64..flen {
                    hdr[i as usize] = fv[i as usize];
                }
                let need: u64 = 5 - flen;
                for i in 0u64..need {
                    hdr[(flen + i) as usize] = chunk[i as usize];
                }
                let len: u64 = load_u16_le(&hdr, 1) as u64;
                if (len ^ 0xffff) == load_u16_le(&hdr, 3) as u64 {
                    self.feed.truncate(0);
                    self.last_block = (hdr[0] & 1) != 0;
                    self.stored_rem = len;
                    self.part = 0;
                    self.have = 0;
                    off = need;
                    if len == 0 {
                        finish_block(self);
                    } else {
                        self.phase = Phase::StoredData;
                    }
                }
            }
        }
        if self.feed.is_empty() && self.bits.at == 0 {
            let mut produced: u64 = 0;
            while off < chunk.len() as u64
                && produced < budget
                && self.bits.count == 0
                && pending(self) == 0
            {
                if matches!(self.phase, Phase::StoredData) && self.stored_rem > 0 {
                    let rem_max: u64 = if self.opts.max_out >= self.total {
                        self.opts.max_out - self.total
                    } else {
                        0
                    };
                    let take: u64 = (chunk.len() as u64 - off)
                        .min(self.stored_rem)
                        .min(budget - produced);
                    if take == 0 || take > rem_max {
                        break;
                    }
                    stored_direct(self, &chunk[off as usize..(off + take) as usize], out);
                    off += take;
                    produced += take;
                    continue;
                }
                if matches!(self.phase, Phase::BlockHeader) && chunk.len() as u64 - off >= 5 {
                    let b0: u8 = chunk[off as usize];
                    if (b0 & 6) == 0 {
                        let len: u64 = load_u16_le(chunk, off + 1) as u64;
                        if (len ^ 0xffff) == load_u16_le(chunk, off + 3) as u64 {
                            self.last_block = (b0 & 1) != 0;
                            self.stored_rem = len;
                            self.part = 0;
                            self.have = 0;
                            off += 5;
                            if len == 0 {
                                finish_block(self);
                            } else {
                                self.phase = Phase::StoredData;
                            }
                            continue;
                        }
                    }
                }
                if matches!(self.phase, Phase::Magic)
                    && self.have == 0
                    && chunk.len() as u64 - off >= 15
                {
                    if load_u32_le(chunk, off) == HEADER_MAGIC_PLAIN
                        && (chunk[(off + 10) as usize] & 6) == 0
                    {
                        off += 10;
                        begin_member(self);
                        continue;
                    }
                }
                break;
            }
            if off == chunk.len() as u64
                && off > 0
                && pending(self) == 0
                && matches!(self.pending_err, None)
            {
                return Ok((chunk.len() as u64, produced));
            }
            if produced >= budget {
                let rem: u64 = chunk.len() as u64 - off;
                buf_reserve(&mut self.feed, rem);
                rt::bytes::buf_copy(&mut self.feed, 0, chunk, off, rem);
                return Ok((chunk.len() as u64, produced));
            }
            let rest = &chunk[off as usize..chunk.len()];
            let made_res: Result<u64, Error> = match 'try_12: {
                let (_, m) = match pump_src(self, rest, true, false, budget - produced, out) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                Ok(Ok(m))
            } {
                Ok(v) => v,
                Err(e) => Err(e),
            };
            match made_res {
                Ok(m) => {
                    produced += m;
                    if self.bits.at < rest.len() as u64 && matches!(self.pending_err, None) {
                        let rem: u64 = rest.len() as u64 - self.bits.at;
                        buf_reserve(&mut self.feed, rem);
                        rt::bytes::buf_copy(&mut self.feed, 0, rest, self.bits.at, rem);
                    }
                    self.bits.at = 0;
                    return Ok((chunk.len() as u64, produced));
                }
                Err(e) => {
                    self.bits.at = 0;
                    if produced > 0 {
                        return Ok((chunk.len() as u64, produced));
                    }
                    return Err(e);
                }
            }
        }
        if !chunk.is_empty() {
            compact_feed(self);
            let at: u64 = self.feed.len() as u64;
            buf_reserve(&mut self.feed, chunk.len() as u64);
            rt::bytes::buf_copy(&mut self.feed, at, chunk, 0, chunk.len() as u64);
        }
        let res: Result<u64, Error> = match 'try_13: {
            let (_, m) = match pump_src(self, b"", false, false, budget, out) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(Ok(m))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        compact_feed(self);
        match res {
            Ok(produced) => Ok((chunk.len() as u64, produced)),
            Err(e) => Err(e),
        }
    }
}

pub(crate) fn settle(
    d: &mut Decoder,
    out: &mut Vec<u8>,
    budget: u64,
) -> Result<(bool, u64), Error> {
    if let Some(drained) = drain_error(d, budget, out)? {
        return Ok((false, drained));
    }
    let (idle, produced) = pump_src(d, b"", false, true, budget, out)?;
    compact_feed(d);
    if !idle {
        return Ok((false, produced));
    }
    if matches!(d.phase, Phase::Magic) && d.have == 0 && d.bits.count == 0 && d.seen_any {
        return Ok((true, produced));
    }
    d.pending_err = Some(Error::Truncated);
    if produced > 0 {
        return Ok((false, produced));
    }
    Err(Error::Truncated)
}

impl Decoder {
    /// Emits up to `max_step` bytes (`0` means every byte) of the tail at end of input, resuming
    /// across calls, and records `is_finished` once the stream ended cleanly. Unlike `finish`, the
    /// cap is the caller's step, so a trailing block smaller than a block-header window is decoded
    /// under that same step instead of being held back or expanded past it.
    pub fn finish_bounded(&mut self, max_step: u64, out: &mut Vec<u8>) -> Result<u64, Error> {
        if self.finished {
            return Ok(0);
        }
        let budget: u64 = if max_step == 0 { u64::MAX } else { max_step };
        let (complete, made) = settle(self, out, budget)?;
        if complete {
            self.finished = true;
        }
        Ok(made)
    }
}

impl Decoder {
    /// Completes the stream: decodes what the staged feed still holds, emits everything staged, then
    /// refuses unless the stream ended cleanly. Returns the total decoded byte count.
    pub fn finish(&mut self, out: &mut Vec<u8>) -> Result<u64, Error> {
        while true {
            let (complete, _made) = settle(self, out, u64::MAX)?;
            if complete {
                break;
            }
        }
        self.finished = true;
        Ok(self.total)
    }
}

/// RFC 1952 §2.3.1 `XFL` header byte for effective DEFLATE compression `level` (`0..=9`; values
/// above `9` clamp to `9`): `2` for maximum compression (`9`), `4` for fastest compression (`1`),
/// and `0` otherwise (`0` stored or `2..=8`).
pub(crate) fn header_xfl(level: u8) -> u8 {
    if level >= 9 {
        0x02
    } else if level == 1 {
        0x04
    } else {
        0x00
    }
}

/// Appends one RFC 1952 member for `input` onto `out` at compression `level` using reusable
/// `scratch` buffers and returns the bytes appended, preserving any existing prefix: a canonical
/// 10-byte header (`MTIME=0`, RFC 1952 `XFL` = `4` at level `1`, `2` at level `>= 9`, `0`
/// otherwise, `OS=3`), an RFC 1951 DEFLATE body from
/// `deflate.deflate_level_with_scratch_into`, and the 8-byte `(CRC32, ISIZE)`
/// trailer. Let `n = input.len()`. Warm calls perform zero heap allocations once `scratch` fits
/// and `out` has enough capacity beyond its existing prefix for both the initial reserve hint and
/// the complete emitted member (10-byte header, DEFLATE body, and 8-byte `(CRC32, ISIZE)`
/// trailer). The reserve hint is `n + deflate.stored_block_count(n) * 5 + 18` at
/// level `0`; otherwise it is `n + 20` for `n < 4`, `n + 82` for `4..=1_024`, and `n / 2 + 82` for
/// larger inputs. Emitting the DEFLATE body may also require transient per-block headroom in `out`
/// while writing each block; see `deflate.deflate_level_with_scratch_into` for those
/// bounds.
/// Output is byte-identical to [[compress_level_into]] across all levels and input sizes.
/// Levels `0..=9` match `deflate` (`0` emits stored blocks of at most 65,535 bytes;
/// `6` is the default); values above `9` clamp to `9`. Every stream decodes with gzip, zlib, and
/// this module.
pub fn compress_level_with_scratch_into(
    input: &[u8],
    level: u8,
    scratch: &mut crate::deflate::CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let base: u64 = out.len() as u64;
    let n: u64 = input.len() as u64;
    let cap: u64 = if level == 0 {
        n + crate::deflate::stored_block_count(n) * 5 + 18
    } else if n < 4 {
        n + 20
    } else if n <= 1_024 {
        n + 82
    } else {
        n / 2 + 82
    };
    rt::vec_::reserve_u8(out, cap);
    let head: [u8; 10] = [
        0x1f,
        0x8b,
        0x08,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        header_xfl(level),
        0x03,
    ];
    out.extend_from_slice(&head);
    let _ = crate::deflate::deflate_level_with_scratch_into(input, level, scratch, out);
    let crc: u32 = rt::hash::crc32_from(0, input);
    let isize: u32 = (n & 0xffff_ffff) as u32;
    let mut trailer: [u8; 8] = [0u8; 8];
    store_u32_le(&mut trailer, 0, crc);
    store_u32_le(&mut trailer, 4, isize);
    out.extend_from_slice(&trailer);
    out.len() as u64 - base
}

/// Appends one RFC 1952 member for `input` onto `out` at the default level (`6`) using reusable
/// `scratch` buffers and returns the bytes appended. Warm zero-allocation requirements match
/// [[compress_level_with_scratch_into]] (at `level = 6`). Output is byte-identical to
/// [[compress_into]].
pub fn compress_with_scratch_into(
    input: &[u8],
    scratch: &mut crate::deflate::CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    compress_level_with_scratch_into(input, 6, scratch, out)
}

/// Appends one RFC 1952 member for `input` onto `out` at compression `level` and returns the
/// bytes appended: a canonical 10-byte header (`MTIME=0`, RFC 1952 `XFL` = `4` at level `1`, `2`
/// at level `>= 9`, `0` otherwise, `OS=3`), an RFC 1951 DEFLATE body from `deflate`,
/// and the 8-byte `(CRC32, ISIZE)` trailer. Delegates to [[compress_level_with_scratch_into]] with
/// a fresh `deflate.CompressScratch`. Levels `0..=9` match `deflate`
/// (`0` emits stored blocks of at most 65,535 bytes; `6` is the default); values above `9` clamp
/// to `9`. Every stream decodes with gzip, zlib, and this module.
pub fn compress_level_into(input: &[u8], level: u8, out: &mut Vec<u8>) -> u64 {
    let mut scratch: crate::deflate::CompressScratch = crate::deflate::CompressScratch::new();
    compress_level_with_scratch_into(input, level, &mut scratch, out)
}

/// Appends one RFC 1952 member for `input` onto `out` at the default level (`6`) and returns the
/// bytes appended.
pub fn compress_into(input: &[u8], out: &mut Vec<u8>) -> u64 {
    compress_level_into(input, 6, out)
}

/// Encodes `input` as one RFC 1952 member at compression `level` (`0..=9`; higher values clamp to
/// `9`).
pub fn compress_level(input: &[u8], level: u8) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let _ = compress_level_into(input, level, &mut out);
    out
}

/// Encodes `input` as one RFC 1952 member at the default level (`6`): a canonical 10-byte header,
/// an RFC 1951 DEFLATE body from `deflate` (LZ77 plus fixed/dynamic Huffman, stored
/// fallback), and the 8-byte `(CRC32, ISIZE)` trailer. Every stream decodes with gzip, zlib, and
/// this module.
pub fn compress(input: &[u8]) -> Vec<u8> {
    compress_level(input, 6)
}

/// A bounded reader over a borrowed descriptor: each next call fills the caller's buffer with at
/// most max_step decoded bytes (64 KiB is a sensible step), reading compressed input only as the
/// decoder needs it. Returns .None once the stream is complete; the descriptor stays the caller's.
#[derive(Clone, Debug)]
pub struct Reader {
    pub(crate) dec: Decoder,
    pub(crate) fd: BorrowedFd,
    pub(crate) buf: Bytes,
    pub(crate) have: u64,
    pub(crate) at: u64,
    pub(crate) eof: bool,
    pub(crate) done: bool,
}

impl Reader {
    pub fn open(fd: BorrowedFd) -> Reader {
        Reader::with_options(
            fd,
            Options {
                max_out: DEFAULT_MAX_OUT,
            },
        )
    }
}

impl Reader {
    pub fn with_options(fd: BorrowedFd, opts: Options) -> Reader {
        Reader {
            dec: Decoder::with_options(opts),
            fd,
            buf: vec![0; READ_CHUNK as usize],
            have: 0,
            at: 0,
            eof: false,
            done: false,
        }
    }
}

impl Reader {
    /// Appends up to max_step decoded bytes to out (`0` means a whole 64 KiB step) and returns how
    /// many, or .None at the end of the stream.
    pub fn next(
        &mut self,
        out: &mut Vec<u8>,
        max_step: u64,
    ) -> Result<Option<u64>, rt::OneOf2<Errno, Error>> {
        if self.done {
            return Ok(None);
        }
        let budget: u64 = if max_step == 0 { READ_CHUNK } else { max_step };
        while true {
            // Drain whatever the decoder already staged before reading another chunk: a small step
            // leaves decoded-but-unhanded input in the feed, and reading on top of it would grow the
            // feed without bound on a high-ratio stream.
            let (_, drained) = self
                .dec
                .push_bounded(&(&self.buf)[..0], budget, out)
                .map_err(rt::OneOf2::B)?;
            if drained > 0 {
                return Ok(Some(drained));
            }
            if self.at < self.have {
                let chunk = &(&self.buf)[self.at as usize..self.have as usize];
                self.at = self.have;
                let (_, made) = self
                    .dec
                    .push_bounded(chunk, budget, out)
                    .map_err(rt::OneOf2::B)?;
                if made > 0 {
                    return Ok(Some(made));
                }
                continue;
            }
            if self.eof {
                let fin: u64 = self
                    .dec
                    .finish_bounded(budget, out)
                    .map_err(rt::OneOf2::B)?;
                if fin > 0 {
                    return Ok(Some(fin));
                }
                self.done = true;
                return Ok(None);
            }
            let win = &mut self.buf[..READ_CHUNK as usize];
            let got: u64 = self.fd.read(win).map_err(rt::OneOf2::A)?;
            if got == 0 {
                self.eof = true;
                self.have = 0;
                self.at = 0;
            } else {
                self.have = got;
                self.at = 0;
            }
        }
        Err(rt::OneOf2::B(Error::Corrupt))
    }
}

impl Reader {
    pub fn bytes_out(&self) -> u64 {
        self.dec.bytes_out()
    }
}

/// Streams a gzip descriptor into sink in 64 KiB chunks under a hard lifetime cap (`max_out`,
/// `std.u64.MAX` for none), never holding the output: `sink` returns false to stop early. Returns
/// the number of bytes handed over.
pub fn decompress_fd(
    fd: BorrowedFd,
    max_out: u64,
    mut sink: impl FnMut(&[u8]) -> bool,
) -> Result<u64, rt::OneOf2<Errno, Error>> {
    let mut reader: Reader = Reader::with_options(fd, Options { max_out });
    let mut buf: Vec<u8> = Vec::<u8>::with_capacity(READ_CHUNK as usize);
    let mut total: u64 = 0;
    while true {
        buf.clear();
        match reader.next(&mut buf, READ_CHUNK)? {
            Some(n) => {
                total += n;
                if !sink(&buf) {
                    break;
                }
            }
            None => break,
        }
    }
    Ok(total)
}
