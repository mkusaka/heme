//! Reading a file: one `open` or `DirFd.open_file_at`, a single 64 KiB `read_from_fd` on warm
//! worker buffers (zero `memset`, zero trailing `read() -> 0` syscall for files `< 64 KiB`), or
//! an 8 KiB head probe on cold `< 64 KiB` buffers, then either the rest of a medium file (`< HUGE`)
//! or an owned descriptor to stream / fan out past `HUGE`.
use crate::*;

/// The 8 KiB head boundary used on cold `< 64 KiB` caller buffers and `read_lean_step` tests.
pub const HEAD_MAX: usize = 8192;

/// Files at or above this size (2 MiB) stream or fan out across parallel `pread` workers.
pub const HUGE: usize = 2097152;

/// Largest walked file one worker buffers whole before switching to chunked streaming: a walk
/// reads `workers` files at once, so buffering each up to `HUGE` multiplied one worker's read size
/// by the worker count (`~2 MiB x 8` on a kernel tree). At `CHUNK` (256 KiB) the per-worker read
/// buffer stays one streaming block and bigger files stream through the same `huge_search_serial`
/// path that already handles every file over `HUGE`. Explicit CLI roots keep `HUGE`.
pub const WALKED_WHOLE_MAX: usize = 262144;

/// The serial streaming block (256 KiB): stays resident in per-core L2 cache across NUL/match passes with flat RSS.
pub const CHUNK: usize = 262144;

/// The warm single-read block (64 KiB), matching ripgrep's binary-detection buffer.
pub const READ_BLOCK: usize = 65536;

/// ripgrep's initial read length when checking a streamed file for a byte-order mark before
/// filling its 64 KiB buffer. Complete lines ending here are searched before any later NUL.
pub const BOM_PEEK: usize = 3;

/// Where ripgrep's read buffer (grep-searcher `LineBuffer`) starts when the byte at `at` is read
/// into it: the lines before that start are searched as text, and the whole buffer that receives
/// the byte is NUL-checked before any of it is searched. The first read returns only the 3 bytes
/// of the BOM peek; each fill then reads into the free space until the new bytes end a line,
/// tripling a full buffer (`READ_BLOCK` at first), and a searched buffer rolls to its last line
/// end. `peek` is false when a stripped byte-order mark already took that first read. `data`
/// holds at least the bytes before `at`. `-A`/`-B`/`-C` keep lines across a roll, which this
/// does not model.
pub fn read_window_start(data: &[u8], at: usize, peek: bool) -> usize {
    let mut cap = READ_BLOCK;
    let mut start: usize = 0;
    let mut end: usize = 0;
    let mut first = peek;
    loop {
        if end - start == cap {
            cap *= 3;
        }
        let next: usize = if first { BOM_PEEK } else { start + cap };
        first = false;
        if next > at {
            return start;
        }
        let lt = last_line_end(&data[..next], end);
        end = next;
        if lt > 0 {
            start = lt;
        }
    }
}

/// Whether reading scans decoded bytes for NUL (`Check`) or allows binary bytes (`Allow`, `-a`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryScan {
    Check,
    Allow,
}

/// File-reading policy: binary NUL detection paired with `-E`/`--encoding` transcoding mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadPolicy {
    pub binary: BinaryScan,
    pub encoding: Encoding,
    pub known_size: Option<usize>,
    /// Applies only to non-transcoded reads (transcoded reads always check `stat_reg_cached`, so non-regular fds take `Load.Huge`).
    pub expect_reg: bool,
}
impl Default for ReadPolicy {
    fn default() -> ReadPolicy {
        ReadPolicy {
            binary: BinaryScan::Check,
            encoding: Encoding::Auto,
            known_size: None,
            expect_reg: false,
        }
    }
}

/// Detected Unicode byte-order mark or active streaming byte-encoding decoder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BomKind {
    None,
    Utf8,
    Utf8Strict,
    Utf16Le,
    Utf16Be,
    Latin1,
    Windows1252,
}

/// Streaming decoder carryover across raw UTF-16 / strict UTF-8 read boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Utf16State {
    pub be: bool,
    pub has_odd: bool,
    pub odd: u8,
    pub pending_hi: u16,
    pub u8_len: u8,
    pub u8_b0: u8,
    pub u8_b1: u8,
    pub u8_b2: u8,
}

impl Utf16State {
    pub fn new(be: bool) -> Utf16State {
        Utf16State {
            be,
            has_odd: false,
            odd: 0,
            pending_hi: 0,
            u8_len: 0,
            u8_b0: 0,
            u8_b1: 0,
            u8_b2: 0,
        }
    }
}

/// Single-compare fast-path BOM sniff (`FF FE` UTF-16LE, `FE FF` UTF-16BE, `EF BB BF` UTF-8).
#[inline]
pub fn detect_bom(data: &[u8]) -> BomKind {
    if data.len() < 2 || data[0] < 0xEF {
        return BomKind::None;
    }
    let b0 = data[0];
    let b1 = data[1];
    if b0 == 0xFF && b1 == 0xFE {
        return BomKind::Utf16Le;
    }
    if b0 == 0xFE && b1 == 0xFF {
        return BomKind::Utf16Be;
    }
    if b0 == 0xEF && b1 == 0xBB && data.len() >= 3 && data[2] == 0xBF {
        return BomKind::Utf8;
    }
    BomKind::None
}

#[inline]
pub fn push_utf8_fffd(dst: &mut Vec<u8>) {
    dst.push(0xEF);
    dst.push(0xBF);
    dst.push(0xBD);
}

/// WHATWG Windows-1252 mapping for bytes `0x80..=0x9F` (undefined C1 slots pass through unchanged).
pub static WIN1252_C1: [u32; 32] = [
    0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x008D, 0x017D, 0x008F, 0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
];

/// Transcodes Windows-1252 / CP1252 bytes into UTF-8 appended to `dst` (fast memcpy for ASCII).
pub fn transcode_win1252_chunk(src: &[u8], dst: &mut Vec<u8>) {
    if src.is_empty() {
        return;
    }
    if is_ascii(src) {
        dst.extend_from_slice(src);
        return;
    }
    reserve(dst, src.len() + (src.len() / 4) + 8);
    let mut run_start: usize = 0;
    for i in 0..src.len() {
        let b = src[i];
        if b >= 0x80 {
            if i > run_start {
                dst.extend_from_slice(&src[run_start..i]);
            }
            let cp = if b < 0xA0 {
                WIN1252_C1[(b - 0x80) as usize]
            } else {
                b as u32
            };
            push_scalar(dst, cp);
            run_start = i + 1;
        }
    }
    if run_start < src.len() {
        dst.extend_from_slice(&src[run_start..]);
    }
}

/// Transcodes a single-byte encoding (`Latin1` or `Windows1252`) chunk into UTF-8.
/// Matches WHATWG / `encoding_rs` / `rg`, where `latin1` / `iso-8859-1` aliases `windows-1252`.
pub fn transcode_byte_enc_chunk(_bom: BomKind, src: &[u8], dst: &mut Vec<u8>) {
    transcode_win1252_chunk(src, dst);
}

#[inline]
pub fn utf8_lead_info(b: u8) -> (u8, u8, u8) {
    if (0xC2..=0xDF).contains(&b) {
        return (2, 0x80, 0xBF);
    }
    if b == 0xE0 {
        return (3, 0xA0, 0xBF);
    }
    if (0xE1..=0xEC).contains(&b) || (0xEE..=0xEF).contains(&b) {
        return (3, 0x80, 0xBF);
    }
    if b == 0xED {
        return (3, 0x80, 0x9F);
    }
    if b == 0xF0 {
        return (4, 0x90, 0xBF);
    }
    if (0xF1..=0xF3).contains(&b) {
        return (4, 0x80, 0xBF);
    }
    if b == 0xF4 {
        return (4, 0x80, 0x8F);
    }
    (0, 0, 0)
}

pub fn save_utf8_pending(st: &mut Utf16State, data: &[u8], from: usize) {
    let rem = data.len() - from;
    st.u8_len = rem as u8;
    st.u8_b0 = if rem >= 1 { data[from] } else { 0 };
    st.u8_b1 = if rem >= 2 { data[from + 1] } else { 0 };
    st.u8_b2 = if rem >= 3 { data[from + 2] } else { 0 };
}

pub fn transcode_utf8_strict_body(data: &[u8], eof: bool, st: &mut Utf16State, dst: &mut Vec<u8>) {
    let n = data.len();
    let mut i: usize = 0;
    while i < n {
        let b = data[i];
        if b < 0x80 {
            let run = i;
            i += 1;
            while i < n && data[i] < 0x80 {
                i += 1;
            }
            dst.extend_from_slice(&data[run..i]);
            continue;
        }
        let (need, lo2, hi2) = utf8_lead_info(b);
        if need == 0 {
            push_utf8_fffd(dst);
            i += 1;
            continue;
        }
        if i + 1 >= n {
            if !eof {
                save_utf8_pending(st, data, i);
                return;
            }
            push_utf8_fffd(dst);
            break;
        }
        let b1 = data[i + 1];
        if b1 < lo2 || b1 > hi2 {
            push_utf8_fffd(dst);
            i += 1;
            continue;
        }
        if need == 2 {
            dst.extend_from_slice(&data[i..i + 2]);
            i += 2;
            continue;
        }
        if i + 2 >= n {
            if !eof {
                save_utf8_pending(st, data, i);
                return;
            }
            push_utf8_fffd(dst);
            break;
        }
        let b2 = data[i + 2];
        if !(0x80..=0xBF).contains(&b2) {
            push_utf8_fffd(dst);
            i += 2;
            continue;
        }
        if need == 3 {
            dst.extend_from_slice(&data[i..i + 3]);
            i += 3;
            continue;
        }
        if i + 3 >= n {
            if !eof {
                save_utf8_pending(st, data, i);
                return;
            }
            push_utf8_fffd(dst);
            break;
        }
        let b3 = data[i + 3];
        if !(0x80..=0xBF).contains(&b3) {
            push_utf8_fffd(dst);
            i += 3;
            continue;
        }
        dst.extend_from_slice(&data[i..i + 4]);
        i += 4;
    }
}

/// Transcodes explicit `-E utf-8` bytes into valid UTF-8, replacing maximal ill-formed subparts
/// with `U+FFFD` (`\xef\xbf\xbd`) matching WHATWG / `encoding_rs::UTF_8` / `rg -E utf-8`.
pub fn transcode_utf8_strict_chunk(st: &mut Utf16State, src: &[u8], eof: bool, dst: &mut Vec<u8>) {
    if st.u8_len == 0 {
        if src.is_empty() {
            return;
        }
        if std::str::from_utf8(src).is_ok() {
            dst.extend_from_slice(src);
            return;
        }
        reserve(dst, src.len() + 16);
        transcode_utf8_strict_body(src, eof, st, dst);
        return;
    }
    let pend = st.u8_len as usize;
    if src.is_empty() {
        if eof {
            push_utf8_fffd(dst);
            st.u8_len = 0;
        }
        return;
    }
    let mut joined = Vec::with_capacity(pend + src.len());
    if pend >= 1 {
        joined.push(st.u8_b0);
    }
    if pend >= 2 {
        joined.push(st.u8_b1);
    }
    if pend >= 3 {
        joined.push(st.u8_b2);
    }
    st.u8_len = 0;
    joined.extend_from_slice(src);
    reserve(dst, joined.len() + 16);
    transcode_utf8_strict_body(&joined[..], eof, st, dst);
}

#[inline]
pub fn push_utf16_unit(st: &mut Utf16State, u: u16, dst: &mut Vec<u8>) {
    if st.pending_hi != 0 {
        if (0xDC00..=0xDFFF).contains(&u) {
            let cp = 0x10000 + (((st.pending_hi - 0xD800) as u32) << 10) + (u - 0xDC00) as u32;
            st.pending_hi = 0;
            dst.push((0xF0 | (cp >> 18)) as u8);
            dst.push((0x80 | ((cp >> 12) & 0x3F)) as u8);
            dst.push((0x80 | ((cp >> 6) & 0x3F)) as u8);
            dst.push((0x80 | (cp & 0x3F)) as u8);
            return;
        }
        push_utf8_fffd(dst);
        st.pending_hi = 0;
    }
    if u < 0x80 {
        dst.push(u as u8);
    } else if u < 0x800 {
        dst.push((0xC0 | (u >> 6)) as u8);
        dst.push((0x80 | (u & 0x3F)) as u8);
    } else if (0xD800..=0xDBFF).contains(&u) {
        st.pending_hi = u;
    } else if (0xDC00..=0xDFFF).contains(&u) {
        push_utf8_fffd(dst);
    } else {
        dst.push((0xE0 | (u >> 12)) as u8);
        dst.push((0x80 | ((u >> 6) & 0x3F)) as u8);
        dst.push((0x80 | (u & 0x3F)) as u8);
    }
}

/// Transcodes raw UTF-16LE/BE bytes `src` into UTF-8 appended to `dst`, preserving odd bytes and
/// unpaired high surrogates in `st` across chunk boundaries (`U+FFFD` on invalid units or odd EOF).
pub fn transcode_utf16_chunk(st: &mut Utf16State, src: &[u8], eof: bool, dst: &mut Vec<u8>) {
    reserve(dst, (src.len() / 2) + 8);
    let mut i: usize = 0;
    if st.has_odd && !src.is_empty() {
        let a = st.odd as u16;
        let b = src[0] as u16;
        st.has_odd = false;
        push_utf16_unit(st, if st.be { (a << 8) | b } else { a | (b << 8) }, dst);
        i = 1;
    }
    let lim: usize = if src.len() > i { src.len() - 1 } else { 0 };
    let lo_off: usize = if st.be { 1 } else { 0 };
    let hi_off: usize = if st.be { 0 } else { 1 };
    while i < lim {
        let lo = src[i + lo_off];
        let hi = src[i + hi_off];
        if st.pending_hi == 0 && hi == 0 && lo < 128 {
            dst.push(lo);
        } else {
            push_utf16_unit(st, lo as u16 | ((hi as u16) << 8), dst);
        }
        i += 2;
    }
    if i < src.len() {
        st.has_odd = true;
        st.odd = src[i];
    }
    if eof {
        if st.pending_hi != 0 {
            push_utf8_fffd(dst);
            st.pending_hi = 0;
        }
        if st.has_odd {
            push_utf8_fffd(dst);
            st.has_odd = false;
        }
    }
}

#[inline]
pub fn is_utf16_bom(b: BomKind) -> bool {
    matches!(b, BomKind::Utf16Le) || matches!(b, BomKind::Utf16Be)
}

#[inline]
pub fn is_byte_enc_bom(b: BomKind) -> bool {
    matches!(b, BomKind::Latin1) || matches!(b, BomKind::Windows1252)
}

#[inline]
pub fn is_utf8_strict_bom(b: BomKind) -> bool {
    matches!(b, BomKind::Utf8Strict)
}

/// Unified streaming decoder from raw descriptor bytes into UTF-8 (`None`/`Utf8` passthrough,
/// `Utf8Strict` WHATWG replacement, `Utf16Le`/`Utf16Be`, and `Latin1`/`Windows1252`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transcoder {
    pub bom: BomKind,
    pub st: Utf16State,
    /// Decoded bytes returned by the initial BOM probe, zero when a BOM consumed it.
    pub peek_len: usize,
}

impl Transcoder {
    pub fn passthrough() -> Transcoder {
        Transcoder {
            bom: BomKind::None,
            st: Utf16State::new(false),
            peek_len: BOM_PEEK,
        }
    }
}

impl Transcoder {
    pub fn from_bom(bom: BomKind) -> Transcoder {
        Transcoder {
            bom,
            st: Utf16State::new(matches!(bom, BomKind::Utf16Be)),
            peek_len: if matches!(bom, BomKind::Utf8) {
                0
            } else {
                BOM_PEEK
            },
        }
    }
}

/// Resolves BOM skip length and active `BomKind` for `enc` against the file head `data`.
/// Whenever `enc` is not `.None`, a UTF-16 BOM (`FF FE` / `FE FF`) always overrides `-E`
/// (matching ripgrep / `encoding_rs_io` BOM precedence), while UTF-8 BOM (`EF BB BF`) strips
/// 3 bytes for `Auto`, `Utf8`, `Latin1`, and `Windows1252`.
pub fn resolve_head_encoding(enc: Encoding, data: &[u8]) -> (BomKind, usize) {
    if matches!(enc, Encoding::None) {
        return (BomKind::None, 0);
    }
    let bom = detect_bom(data);
    if matches!(bom, BomKind::Utf16Le) || matches!(bom, BomKind::Utf16Be) {
        return (bom, 2);
    }
    match enc {
        Encoding::None => (BomKind::None, 0),
        Encoding::Auto => {
            if matches!(bom, BomKind::Utf8) {
                (BomKind::Utf8, 3)
            } else {
                (BomKind::None, 0)
            }
        }
        Encoding::Utf8 => {
            if matches!(bom, BomKind::Utf8) {
                (BomKind::Utf8Strict, 3)
            } else {
                (BomKind::Utf8Strict, 0)
            }
        }
        Encoding::Utf16 => (BomKind::Utf16Le, 0),
        Encoding::Utf16Le => (BomKind::Utf16Le, 0),
        Encoding::Utf16Be => (BomKind::Utf16Be, 0),
        Encoding::Latin1 => {
            if matches!(bom, BomKind::Utf8) {
                (BomKind::Latin1, 3)
            } else {
                (BomKind::Latin1, 0)
            }
        }
        Encoding::Windows1252 => {
            if matches!(bom, BomKind::Utf8) {
                (BomKind::Windows1252, 3)
            } else {
                (BomKind::Windows1252, 0)
            }
        }
    }
}

impl Transcoder {
    pub fn sniff(enc: Encoding, data: &[u8]) -> (Transcoder, usize) {
        let (bom, skip) = resolve_head_encoding(enc, data);
        (Transcoder::from_bom(bom), skip)
    }
}

impl Transcoder {
    #[inline]
    pub fn needs_decode(self) -> bool {
        is_utf16_bom(self.bom) || is_byte_enc_bom(self.bom) || is_utf8_strict_bom(self.bom)
    }
}

impl Transcoder {
    pub fn decode_chunk(&mut self, src: &[u8], eof: bool, dst: &mut Vec<u8>) {
        if is_utf16_bom(self.bom) {
            transcode_utf16_chunk(&mut self.st, src, eof, dst);
        } else if is_utf8_strict_bom(self.bom) {
            transcode_utf8_strict_chunk(&mut self.st, src, eof, dst);
        } else if is_byte_enc_bom(self.bom) {
            if !src.is_empty() {
                transcode_byte_enc_chunk(self.bom, src, dst);
            }
        } else if !src.is_empty() {
            dst.extend_from_slice(src);
        }
    }
}

/// Decode the first raw read into an empty buffer. A multibyte character can expand the
/// three-byte probe or straddle its end, so record the output length before decoding the rest.
pub fn decode_head(tc: &mut Transcoder, src: &[u8], skip: usize, eof: bool, dst: &mut Vec<u8>) {
    if skip > 0 {
        tc.peek_len = 0;
        tc.decode_chunk(&src[skip..], eof, dst);
        return;
    }
    let end = BOM_PEEK.min(src.len());
    tc.decode_chunk(&src[..end], eof && end == src.len(), dst);
    tc.peek_len = dst.len();
    if end < src.len() {
        tc.decode_chunk(&src[end..], eof, dst);
    }
}

impl Transcoder {
    /// Reads up to `step` bytes from `fd` and appends decoded UTF-8 to `dst`; returns `true` at EOF.
    pub fn read_decoded(
        &mut self,
        fd: &os::Fd,
        step: usize,
        raw: &mut Vec<u8>,
        dst: &mut Vec<u8>,
    ) -> Result<bool, os::Errno> {
        if !self.needs_decode() {
            return Ok(read_append(fd, dst, step, step)? == 0);
        }
        raw.clear();
        let got = read_append(fd, raw, step, step)?;
        if got == 0 {
            self.decode_chunk(&raw[..], true, dst);
            return Ok(true);
        }
        self.decode_chunk(&raw[..], false, dst);
        Ok(false)
    }
}

/// What opening a file answered: a binary file (first NUL offset), a whole file in the buffer, an
/// owned linear descriptor to stream (`Huge` or `HugeBom`), or the `errno` to report.
#[derive(Debug)]
pub enum Load {
    Binary {
        at: usize,
        stream: bool,
        peek_len: usize,
    },
    Whole,
    Huge {
        fd: os::Fd,
        size: usize,
    },
    HugeBom {
        fd: os::Fd,
        size: usize,
        tc: Transcoder,
    },
    Failed {
        code: i32,
    },
}

pub fn read_policy(opts: &Options) -> ReadPolicy {
    ReadPolicy {
        binary: if opts.text {
            BinaryScan::Allow
        } else {
            BinaryScan::Check
        },
        encoding: opts.encoding,
        ..ReadPolicy::default()
    }
}

/// Reads `path` into `into` in one 64 KiB `read()` syscall when `into` is pre-warmed (`>= 64 KiB`),
/// or probes `HEAD_MAX` (8 KiB) first on cold `< 64 KiB` buffers.
pub fn read_lean(path: &[u8], into: &mut Vec<u8>, policy: ReadPolicy) -> Load {
    let step: usize = if into.capacity() >= READ_BLOCK {
        READ_BLOCK
    } else {
        HEAD_MAX
    };
    read_lean_step(path, into, step, policy)
}

/// Zero-copy `DirFd`-relative `read_lean` directly out of NUL-terminated `names[off..off + len]`.
pub fn read_lean_in_dir(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    into: &mut Vec<u8>,
    policy: ReadPolicy,
) -> Load {
    into.clear();
    let opened = match (|| -> Result<Result<os::Fd, i32>, os::Errno> {
        Ok(Ok(dir.open_file_at_in(names, off, len)?))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    match opened {
        Err(code) => Load::Failed { code },
        Ok(fd) => read_lean_fd64(fd, into, policy, WALKED_WHOLE_MAX),
    }
}

/// `read_lean` with an explicit per-call cap during the 8 KiB head loop (for short-read tests).
pub fn read_lean_step(
    path: &[u8],
    into: &mut Vec<u8>,
    head_step: usize,
    policy: ReadPolicy,
) -> Load {
    into.clear();
    let opened =
        match (|| -> Result<Result<os::Fd, i32>, os::Errno> { Ok(Ok(open_read_bytes(path)?)) })() {
            Ok(v) => v,
            Err(os::Errno { code }) => Err(code),
        };
    match opened {
        Err(code) => Load::Failed { code },
        Ok(fd) => read_lean_fd(fd, into, head_step, HUGE, policy),
    }
}

/// Returns `(is_regular, size)` from a single `fstat(2)` call (`S_IFREG`).
pub fn fd_stat_reg(fd: &os::Fd) -> (bool, usize) {
    (|| -> Result<(bool, usize), os::Errno> {
        let st = fd.fstat()?;
        if (sys::stat_mode(st) & 0xF000) == 0x8000 {
            let sz = sys::stat_size(st);
            Ok((true, if sz > 0 { sz as usize } else { 0 }))
        } else {
            Ok((false, 0))
        }
    })()
    .unwrap_or((false, 0))
}

pub fn stat_reg_cached(fd: &os::Fd, cached: &mut Option<(bool, usize)>) -> (bool, usize) {
    match *cached {
        Some(v) => v,
        None => {
            let v = fd_stat_reg(fd);
            *cached = Some(v);
            v
        }
    }
}

/// Reads and transcodes a regular file whose initial raw chunk sits in `raw` through `tc`.
/// The caller (`read_lean_fd_body`) has already verified `fd` is regular via `stat_reg_cached`.
pub fn finish_read_transcoded_fd(
    fd: os::Fd,
    tc: &mut Transcoder,
    bom_skip: usize,
    known: usize,
    raw: &mut Vec<u8>,
    into: &mut Vec<u8>,
    check_binary: bool,
    whole_max: usize,
) -> Load {
    let mut binary_at: Option<usize> = None;
    let mut binary_stream = false;
    let mut is_huge = false;
    let huge_raw_min: usize = if is_utf16_bom(tc.bom) {
        whole_max * 2
    } else {
        whole_max
    };
    into.clear();
    let failed: Option<i32> = match (|| -> Result<Option<i32>, os::Errno> {
        let first_eof = known > 0 && raw.len() == known;
        let rv0 = &raw[..];
        let head_hi: usize = if rv0.len() <= HEAD_MAX {
            rv0.len()
        } else {
            HEAD_MAX
        };
        let head_eof = first_eof && head_hi == rv0.len();
        decode_head(tc, &rv0[..head_hi], bom_skip, head_eof, into);
        if check_binary && !into.is_empty() {
            let nul = find_nul_range(&into[..], 0, into.len());
            if nul < into.len() {
                binary_at = Some(nul);
            }
        }
        if rv0.len() > head_hi && binary_at.is_none() {
            let prev0 = into.len();
            tc.decode_chunk(&rv0[head_hi..], first_eof, into);
            if check_binary && into.len() > prev0 {
                let nul = find_nul_range(&into[..], prev0, into.len());
                if nul < into.len() {
                    binary_at = Some(nul);
                    binary_stream = true;
                }
            }
        }
        if !first_eof && binary_at.is_none() {
            if known >= huge_raw_min {
                is_huge = true;
            } else {
                loop {
                    raw.clear();
                    let more = os::read_from_fd(raw, &fd, READ_BLOCK)?;
                    let prev_out = into.len();
                    if more == 0 {
                        tc.decode_chunk(&raw[..], true, into);
                        break;
                    }
                    tc.decode_chunk(&raw[..], false, into);
                    if check_binary {
                        let nul = find_nul_range(&into[..], prev_out, into.len());
                        if nul < into.len() {
                            binary_at = Some(nul);
                            binary_stream = true;
                            break;
                        }
                    }
                    if into.len() >= whole_max {
                        is_huge = true;
                        break;
                    }
                }
            }
        }
        Ok(None)
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Some(code),
    };
    match failed {
        Some(code) => {
            into.clear();
            os::close_quiet(fd);
            Load::Failed { code }
        }
        None => match binary_at {
            Some(at) => {
                os::close_quiet(fd);
                Load::Binary {
                    at,
                    stream: binary_stream,
                    peek_len: tc.peek_len,
                }
            }
            None => {
                if is_huge {
                    Load::HugeBom {
                        fd,
                        size: 0,
                        tc: *tc,
                    }
                } else {
                    os::close_quiet(fd);
                    Load::Whole
                }
            }
        },
    }
}

/// Whether `data` is an incomplete 1–2 byte prefix of a UTF-8 or UTF-16 BOM (`EF`, `EF BB`, `FE`, `FF`).
#[inline]
pub fn has_partial_bom(enc: Encoding, data: &[u8]) -> bool {
    if matches!(enc, Encoding::None) || data.len() >= 3 {
        return false;
    }
    if data.len() == 1 {
        let b0 = data[0];
        return b0 == 0xEF || b0 == 0xFE || b0 == 0xFF;
    }
    data.len() == 2 && data[0] == 0xEF && data[1] == 0xBB
}

pub fn sniff_head_encoding(
    enc: Encoding,
    into: &mut Vec<u8>,
    raw_enc: &mut Vec<u8>,
) -> (Transcoder, usize) {
    if matches!(enc, Encoding::Auto) {
        if into.len() < 2 || into[0] < 0xEF {
            return (Transcoder::passthrough(), 0);
        }
    } else if matches!(enc, Encoding::None) {
        return (Transcoder::passthrough(), 0);
    }
    let (tc, skip) = Transcoder::sniff(enc, &into[..]);
    if tc.needs_decode() {
        let cap: usize = if into.len() > READ_BLOCK {
            into.len()
        } else {
            READ_BLOCK
        };
        *raw_enc = Vec::with_capacity(cap);
        raw_enc.extend_from_slice(&into[..]);
        into.clear();
    } else if matches!(tc.bom, BomKind::Utf8) {
        into.drain(..3);
    }
    (tc, skip)
}

/// Fast 64 KiB+ reader reusing warmed `into` capacity (`cap >= READ_BLOCK`) across files.
pub fn read_lean_fd64(
    fd: os::Fd,
    into: &mut Vec<u8>,
    policy: ReadPolicy,
    whole_max: usize,
) -> Load {
    if into.capacity() < READ_BLOCK {
        *into = Vec::with_capacity(READ_BLOCK);
    } else {
        into.clear();
    }
    read_lean_fd(fd, into, READ_BLOCK, whole_max, policy)
}

/// Continues reading an already-opened descriptor whose initial `first_got` bytes (`init_cap`
/// buffer capacity) are already stored in `into`, avoiding a close/reopen/reread when the single-read
/// fast path hits a full buffer or a potential BOM byte.
pub fn read_lean_fd_from_head(
    fd: os::Fd,
    into: &mut Vec<u8>,
    init_cap: usize,
    first_got: usize,
    init_eof: bool,
    whole_max: usize,
    policy: ReadPolicy,
) -> Load {
    read_lean_fd_body(
        fd, into, true, init_cap, first_got, init_eof, whole_max, policy,
    )
}

/// Unified descriptor reader: takes the single-syscall 64 KiB fast path when `head_step >= READ_BLOCK`
/// and `into.cap() >= READ_BLOCK`, otherwise steps the first `HEAD_MAX` (8 KiB) in `head_step` increments.
/// Always verifies short reads via `regular_file_size`, looping to true EOF on FIFOs/pipes/growing files.
pub fn read_lean_fd(
    fd: os::Fd,
    into: &mut Vec<u8>,
    head_step: usize,
    whole_max: usize,
    policy: ReadPolicy,
) -> Load {
    let fast64 = head_step >= READ_BLOCK && into.capacity() >= READ_BLOCK;
    let init_cap = into.capacity();
    let mut init_eof = false;
    let mut first_got: usize = 0;
    let head_err: Option<i32> = match (|| -> Result<Option<i32>, os::Errno> {
        if fast64 {
            first_got = os::read_from_fd(into, &fd, READ_BLOCK)?;
            init_eof = first_got == 0;
        } else {
            while into.len() < HEAD_MAX {
                let rem = HEAD_MAX - into.len();
                let ask: usize = if head_step > 0 && head_step < rem {
                    head_step
                } else {
                    rem
                };
                if read_append(&fd, into, rem, ask)? == 0 {
                    init_eof = true;
                    break;
                }
            }
        }
        Ok(None)
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Some(code),
    };
    if let Some(code) = head_err {
        into.clear();
        os::close_quiet(fd);
        return Load::Failed { code };
    }
    read_lean_fd_body(
        fd, into, fast64, init_cap, first_got, init_eof, whole_max, policy,
    )
}

pub fn read_lean_fd_body(
    fd: os::Fd,
    into: &mut Vec<u8>,
    fast64: bool,
    init_cap: usize,
    first_got: usize,
    init_eof: bool,
    whole_max: usize,
    policy: ReadPolicy,
) -> Load {
    let check_binary = matches!(policy.binary, BinaryScan::Check);
    let enc = policy.encoding;
    let mut binary_at: Option<usize> = None;
    let mut huge_size: usize = 0;
    let mut stream_non_reg = false;
    let mut tc = Transcoder::passthrough();
    let mut bom_skip: usize = 0;
    let mut raw_enc = Vec::new();
    let mut stat_cached: Option<(bool, usize)> = None;
    let failed: Option<i32> = match (|| -> Result<Option<i32>, os::Errno> {
        let mut eof = init_eof;
        let mut got = first_got;
        while !eof && has_partial_bom(enc, &into[..]) {
            let need = 3 - into.len();
            let n = os::read_from_fd(into, &fd, need)?;
            if n == 0 {
                eof = true;
            } else {
                got += n;
            }
        }
        let (tc_res, sk_res) = sniff_head_encoding(enc, into, &mut raw_enc);
        tc = tc_res;
        bom_skip = sk_res;
        if !tc.needs_decode() {
            if check_binary && !into.is_empty() {
                let nul = find_nul_range(&into[..], 0, into.len());
                if nul < into.len() {
                    binary_at = Some(nul);
                }
            }
            if !fast64 && !eof && binary_at.is_none() {
                while into.len() < READ_BLOCK {
                    let prev = into.len();
                    let rem = READ_BLOCK - prev;
                    if read_append(&fd, into, rem, rem)? == 0 {
                        eof = true;
                        break;
                    }
                    if check_binary {
                        let nul = find_nul_range(&into[..], prev, into.len());
                        if nul < into.len() {
                            binary_at = Some(nul);
                            break;
                        }
                    }
                }
            }
            let mut probed_short = false;
            if !eof
                && binary_at.is_none()
                && fast64
                && policy.expect_reg
                && policy.known_size.is_none()
                && got > 0
                && got < READ_BLOCK
            {
                // A short read is never EOF proof, even on `DT_REG`: Linux `/proc` and `/sys`
                // `seq_file` entries report `st_size == 0` and hand out ~4 KiB per read, and
                // FUSE/NFS may return short. Only a 0-byte read proves EOF, and it costs the same
                // one syscall as the `fstat(2)` it replaces; anything else falls through to the
                // sized loop below, which keeps reading until `read == 0`.
                let prev = into.len();
                if os::read_from_fd(into, &fd, READ_BLOCK)? == 0 {
                    eof = true;
                } else {
                    probed_short = true;
                    if check_binary {
                        let nul = find_nul_range(&into[..], prev, into.len());
                        if nul < into.len() {
                            binary_at = Some(nul);
                        }
                    }
                }
            }
            if !eof && binary_at.is_none() {
                let bom_len: usize = if matches!(tc.bom, BomKind::Utf8) {
                    3
                } else {
                    0
                };
                let known: usize = match policy.known_size {
                    Some(ks) => {
                        stat_cached = Some((true, ks));
                        ks
                    }
                    None => stat_reg_cached(&fd, &mut stat_cached).1,
                };
                let target_len: usize = known.saturating_sub(bom_len);
                let done_fast =
                    fast64 && !probed_short && known > 0 && got == known && got < init_cap;
                let done_step = !fast64 && known > 0 && known == into.len() + bom_len;
                if target_len >= whole_max {
                    huge_size = target_len;
                } else if known == 0
                    && !policy.expect_reg
                    && into.len() >= READ_BLOCK
                    && !stat_reg_cached(&fd, &mut stat_cached).0
                {
                    stream_non_reg = true;
                } else if !done_fast && !done_step {
                    if target_len > into.len() {
                        let more = target_len - into.len();
                        reserve(into, more);
                    }
                    loop {
                        let prev = into.len();
                        let more: usize = if fast64 && target_len > prev {
                            os::read_from_fd(into, &fd, READ_BLOCK)?
                        } else {
                            read_append(&fd, into, READ_BLOCK, READ_BLOCK)?
                        };
                        if more == 0 {
                            break;
                        }
                        if check_binary {
                            let nul = find_nul_range(&into[..], prev, into.len());
                            if nul < into.len() {
                                binary_at = Some(nul);
                                break;
                            }
                        }
                        if known == 0
                            && !policy.expect_reg
                            && into.len() >= READ_BLOCK
                            && !stat_reg_cached(&fd, &mut stat_cached).0
                        {
                            stream_non_reg = true;
                            break;
                        }
                        if known > 0
                            && into.len() >= target_len
                            && ((fast64 && first_got >= init_cap)
                                || (!fast64 && known > READ_BLOCK))
                        {
                            break;
                        }
                        if into.len() >= whole_max {
                            let k2: usize = if known >= into.len() + bom_len {
                                known
                            } else {
                                os::regular_file_size(&fd)
                            };
                            let live_target: usize = k2.saturating_sub(bom_len);
                            huge_size = if live_target >= whole_max {
                                live_target
                            } else {
                                0
                            };
                            break;
                        }
                    }
                }
            }
        }
        Ok(None)
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Some(code),
    };
    if failed.is_none() && tc.needs_decode() {
        let (is_reg, known) = stat_reg_cached(&fd, &mut stat_cached);
        if !is_reg {
            *into = raw_enc;
            return Load::Huge { fd, size: 0 };
        }
        return finish_read_transcoded_fd(
            fd,
            &mut tc,
            bom_skip,
            known,
            &mut raw_enc,
            into,
            check_binary,
            whole_max,
        );
    }
    match failed {
        Some(code) => {
            into.clear();
            os::close_quiet(fd);
            Load::Failed { code }
        }
        None => match binary_at {
            Some(at) => {
                if !stat_reg_cached(&fd, &mut stat_cached).0 {
                    if matches!(tc.bom, BomKind::Utf8) {
                        Load::HugeBom { fd, size: 0, tc }
                    } else {
                        Load::Huge { fd, size: 0 }
                    }
                } else {
                    os::close_quiet(fd);
                    Load::Binary {
                        at,
                        stream: at >= READ_BLOCK,
                        peek_len: tc.peek_len,
                    }
                }
            }
            None => {
                if stream_non_reg || huge_size >= whole_max || into.len() >= whole_max {
                    let bom_len: usize = if matches!(tc.bom, BomKind::Utf8) {
                        3
                    } else {
                        0
                    };
                    let raw_sz: usize = if stream_non_reg {
                        0
                    } else if huge_size >= whole_max {
                        huge_size
                    } else {
                        let rs = os::regular_file_size(&fd);
                        rs.saturating_sub(bom_len)
                    };
                    if matches!(tc.bom, BomKind::Utf8) {
                        Load::HugeBom {
                            fd,
                            size: raw_sz,
                            tc,
                        }
                    } else {
                        Load::Huge { fd, size: raw_sz }
                    }
                } else {
                    os::close_quiet(fd);
                    Load::Whole
                }
            }
        },
    }
}

/// Appends one read of at most `count` bytes from `fd` to `into`, taking the zero-memset
/// `read_from_fd` fast path whenever `into`'s spare capacity is non-zero and does not exceed
/// `count` (or `read_from_fd_upto` when `into` has no spare capacity, so a zero cap reads
/// nothing and a small cap never reads past `count` after growth).
pub fn read_append(
    fd: &os::Fd,
    into: &mut Vec<u8>,
    spare: usize,
    count: usize,
) -> Result<usize, os::Errno> {
    if into.capacity() == 0 && spare == count {
        *into = Vec::with_capacity(count);
    } else {
        reserve(into, spare);
    }
    let start = into.len();
    let free = into.capacity() - start;
    if count == 0 {
        return Ok(0);
    }
    if free == 0 {
        return os::read_from_fd_upto(into, fd, count);
    }
    if free <= count {
        return os::read_from_fd(into, fd, 0);
    }
    let end = os::io_end(start, start + count);
    into.resize(end, 0);
    let n = match (|| -> Result<usize, os::Errno> {
        let tail = &mut into[start..end];
        fd.read(tail)
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => {
            into.truncate(start);
            return Err(os::Errno { code });
        }
    };
    into.truncate(start + n);
    Ok(n)
}

/// The end of the last complete record in `data`: the byte after the last `term` at or after
/// `from`, or 0 when there is none, so a block is processed a whole record at a time.
pub fn last_term_end(data: &[u8], from: usize, term: u8) -> usize {
    let mut i = data.len();
    while i > from {
        if data[i - 1] == term {
            return i;
        }
        i -= 1;
    }
    0
}

/// The end of the last complete line in `data` (`last_term_end` at `\n`).
pub fn last_line_end(data: &[u8], from: usize) -> usize {
    last_term_end(data, from, NL)
}
