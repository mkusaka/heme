//! `pkg/zstd/zstd/lib.blood`.
use super::*;

pub const DEFAULT_MAX_OUT: u64 = 67_108_864;

/// Why a frame was refused; `std.text.show` writes the variant (e.g. `Error.Corrupt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    BadMagic,
    Corrupt,
    OutputTooLarge,
    UnsupportedDict,
    DictMismatch,
    WindowTooLarge,
    ChecksumMismatch,
    Truncated,
}
rt::shown_piece!(Error);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::BadMagic => f.write_str("Error.BadMagic"),
            Error::Corrupt => f.write_str("Error.Corrupt"),
            Error::OutputTooLarge => f.write_str("Error.OutputTooLarge"),
            Error::UnsupportedDict => f.write_str("Error.UnsupportedDict"),
            Error::DictMismatch => f.write_str("Error.DictMismatch"),
            Error::WindowTooLarge => f.write_str("Error.WindowTooLarge"),
            Error::ChecksumMismatch => f.write_str("Error.ChecksumMismatch"),
            Error::Truncated => f.write_str("Error.Truncated"),
        }
    }
}

/// RFC 8878 §3.1.1 standard frame magic number (little-endian).
pub const FRAME_MAGIC: u64 = 0xfd2f_b528;

/// Lowest RFC 8878 §3.1.2 skippable-frame magic number (inclusive).
pub const SKIPPABLE_MAGIC_MIN: u64 = 0x184d_2a50;

/// Highest RFC 8878 §3.1.2 skippable-frame magic number (inclusive).
pub const SKIPPABLE_MAGIC_MAX: u64 = 0x184d_2a5f;

/// RFC 8878 §5 formatted dictionary magic number (little-endian).
pub const DICT_MAGIC: u32 = 0xec30_a437;

/// Smallest RFC 8878 window exponent (1 KiB).
pub const MIN_WINDOW_LOG: u64 = 10;

pub(crate) const MAX_ENCODE_WINDOW_LOG: u64 = 23;

/// Largest accepted RFC 8878 window exponent (matches `zstd`'s `ZSTD_WINDOWLOG_MAX`).
pub const MAX_DECODE_WINDOW_LOG: u64 = 31;

/// Largest accepted non-single-segment decoded window size (2 GiB, `1 << MAX_DECODE_WINDOW_LOG`).
pub const MAX_DECODE_WINDOW: u64 = 2_147_483_648;

/// Maximum RFC 8878 uncompressed or compressed block size (128 KiB).
pub const BLOCK_MAX: u64 = 131_072;

/// Reports whether `magic` falls in the RFC 8878 §3.1.2 skippable-frame range.
#[inline]
pub fn is_skippable_magic(magic: u64) -> bool {
    magic >= SKIPPABLE_MAGIC_MIN && magic <= SKIPPABLE_MAGIC_MAX
}

/// Upper bound on eager output pre-allocation from an untrusted `Frame_Content_Size` header so a
/// crafted multi-gigabyte declaration with a large `max_out` cannot OOM before real blocks decode.
pub(crate) const SAFE_PREALLOC_CAP: u64 = 16_777_216;

/// Per-frame compression knobs. `Encoder.with_options` and [[compress_options_with_scratch_into]]
/// clamp `window_log` to `10..=23`, so any value here selects a valid RFC 8878 window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncodeOptions {
    pub window_log: u64,
    pub checksum: bool,
    pub content_size: Option<u64>,
}
rt::shown_piece!(EncodeOptions);
impl std::fmt::Display for EncodeOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "EncodeOptions {{ window_log: {}, checksum: {}, content_size: {} }}",
            self.window_log,
            self.checksum,
            rt::Shown(&self.content_size)
        )
    }
}

impl EncodeOptions {
    /// The default 128 KiB window with a per-frame content checksum.
    pub fn standard() -> EncodeOptions {
        EncodeOptions {
            window_log: 17,
            checksum: true,
            content_size: None,
        }
    }
}

impl EncodeOptions {
    /// A 4 KiB window for small payloads, where history heavier than the data buys nothing.
    pub fn small() -> EncodeOptions {
        EncodeOptions {
            window_log: 12,
            checksum: true,
            content_size: None,
        }
    }
}

/// Why an encoder refused to finish a frame: `EncodeOptions.content_size` promised a length the
/// bytes `push` delivered did not reach, so the frame header already written would lie about the
/// data behind it and every decoder would read the frame as `Corrupt` or `Truncated`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeError {
    ContentSizeMismatch,
}
rt::shown_piece!(EncodeError);
impl std::fmt::Display for EncodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EncodeError::ContentSizeMismatch => f.write_str("EncodeError.ContentSizeMismatch"),
        }
    }
}

/// Per-stream decompression knobs: the aggregate output cap (a hard bound, exactly like
/// [[decompress]]'s `max_out`: pass `std.u64.MAX` for a stream whose size is already bounded
/// elsewhere, never `0`) and the largest accepted window. Live window memory is bounded by
/// `<= 2 * min(declared_window, max_window) + 128 KiB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeOptions {
    pub max_out: u64,
    pub max_window: u64,
    pub reject_large_window: bool,
}
rt::shown_piece!(DecodeOptions);
impl std::fmt::Display for DecodeOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "DecodeOptions {{ max_out: {}, max_window: {}, reject_large_window: {} }}",
            self.max_out, self.max_window, self.reject_large_window
        )
    }
}

impl DecodeOptions {
    /// The default cap (`DEFAULT_MAX_OUT`) and an 8 MiB window ceiling.
    pub fn standard() -> DecodeOptions {
        DecodeOptions {
            max_out: DEFAULT_MAX_OUT,
            max_window: 8_388_608,
            reject_large_window: false,
        }
    }
}

impl DecodeOptions {
    /// Strict options that fail a frame whose declared window exceeds `max_window` instead of
    /// clamping its history window silently.
    pub fn strict_window(max_out: u64, max_window: u64) -> DecodeOptions {
        DecodeOptions {
            max_out,
            max_window,
            reject_large_window: true,
        }
    }
}

/// The structural fields of an RFC 8878 standard frame header, without decoding blocks.
/// `header_len` counts from the first byte passed to the parser through the last header byte
/// (including the 4-byte magic for [[inspect_frame_header]], or starting at the descriptor byte
/// for [[parse_frame_descriptor]]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHeaderInfo {
    pub window: u64,
    pub content_size: Option<u64>,
    pub dict_id: u32,
    pub has_checksum: bool,
    pub single_segment: bool,
    pub header_len: u64,
}
rt::shown_piece!(FrameHeaderInfo);
impl std::fmt::Display for FrameHeaderInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "FrameHeaderInfo {{ window: {}, content_size: {}, dict_id: {}, has_checksum: {}, single_segment: {}, header_len: {} }}",
            self.window,
            rt::Shown(&self.content_size),
            self.dict_id,
            self.has_checksum,
            self.single_segment,
            self.header_len
        )
    }
}

/// The three non-reserved RFC 8878 §3.1.1.2.2 block types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Raw,
    Rle,
    Compressed,
}
rt::shown_piece!(BlockKind);
impl std::fmt::Display for BlockKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BlockKind::Raw => f.write_str("BlockKind.Raw"),
            BlockKind::Rle => f.write_str("BlockKind.Rle"),
            BlockKind::Compressed => f.write_str("BlockKind.Compressed"),
        }
    }
}

/// Decoded 3-byte RFC 8878 block header (`Last_Block`, `Block_Type`, `Block_Size`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockHeader {
    pub last: bool,
    pub kind: BlockKind,
    pub size: u64,
}
rt::shown_piece!(BlockHeader);
impl std::fmt::Display for BlockHeader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "BlockHeader {{ last: {}, kind: {}, size: {} }}",
            self.last, self.kind, self.size
        )
    }
}

impl BlockHeader {
    /// Wire payload bytes following this block header (`1` for RLE, `size` otherwise).
    #[inline]
    pub fn wire_len(self) -> u64 {
        match self.kind {
            BlockKind::Rle => 1,
            BlockKind::Raw | BlockKind::Compressed => self.size,
        }
    }
}

/// An RFC 8878 dictionary: either a formatted zstd dictionary (magic `0xEC30A437`, entropy
/// tables, repeat offsets, content) or raw content treated as the history suffix. Owns a copy of
/// its bytes so it may outlive the slice passed to [[Dict.parse]] or [[Dict.raw_content]].
#[derive(Clone, Debug)]
pub struct Dict {
    pub(crate) id: u32,
    pub(crate) raw: Vec<u8>,
    pub(crate) content_off: u64,
    pub(crate) has_tables: bool,
    pub(crate) r0: u64,
    pub(crate) r1: u64,
    pub(crate) r2: u64,
    pub(crate) huff_log: u64,
    pub(crate) huff_rows: Vec<u16>,
    pub(crate) ll: SeqTableMeta,
    pub(crate) of: SeqTableMeta,
    pub(crate) ml: SeqTableMeta,
    pub(crate) seq_rows: Vec<u64>,
}

impl Dict {
    /// The RFC 8878 Dictionary_ID of `d`, or `0` when it has none (raw content or a formatted
    /// dictionary whose Dictionary_ID is 0).
    pub fn id(&self) -> u32 {
        self.id
    }
}

impl Dict {
    /// A raw-content dictionary: `content` is copied as the past history suffix and frames carry
    /// Dictionary_ID `0`, repeat offsets `[1, 4, 8]`, and no preloaded entropy tables.
    pub fn raw_content(content: &[u8]) -> Dict {
        let mut raw: Vec<u8> = Vec::with_capacity(content.len());
        raw.extend_from_slice(content);
        Dict {
            id: 0,
            raw,
            content_off: 0,
            has_tables: false,
            r0: 1,
            r1: 4,
            r2: 8,
            huff_log: 0,
            huff_rows: Vec::new(),
            ll: seq_meta_new(),
            of: seq_meta_new(),
            ml: seq_meta_new(),
            seq_rows: Vec::new(),
        }
    }
}

impl Dict {
    /// Parses a formatted RFC 8878 §5 dictionary or wraps `raw` as raw-content dictionary. RFC 8878
    /// §5 reserves Dictionary_ID 0 for "no Dictionary_ID"; like zstd 1.6.0, this parser accepts it as
    /// an unidentified dictionary. A formatted dictionary must have a valid Huffman table, valid OF, ML
    /// and LL FSE tables in that order, three repeat offsets in `1..=content.len`, and nonzero content.
    pub fn parse(raw: &[u8]) -> Result<Dict, Error> {
        if raw.len() >= 8 && load_u32_le(raw, 0) == DICT_MAGIC {
            let id: u32 = load_u32_le(raw, 4);
            let mut tmp_huff: Huff = Huff {
                log: 0,
                rows: Vec::new(),
                rows2: Vec::new(),
                has_rows2: false,
            };
            let mut tmp_ll: SeqTableMeta = seq_meta_new();
            let mut tmp_of: SeqTableMeta = seq_meta_new();
            let mut tmp_ml: SeqTableMeta = seq_meta_new();
            let mut tmp_rows: Vec<u64> = Vec::new();
            let mut at0: u64 = 8;
            let at: u64 = dict_parse_entropy(
                raw,
                &mut at0,
                &mut tmp_huff,
                &mut tmp_ll,
                &mut tmp_of,
                &mut tmp_ml,
                &mut tmp_rows,
            )?;
            if raw.len() as u64 - at < 12 {
                return Err(Error::Truncated);
            }
            let r0: u64 = load_u32_le(raw, at) as u64;
            let r1: u64 = load_u32_le(raw, at + 4) as u64;
            let r2: u64 = load_u32_le(raw, at + 8) as u64;
            let content_off: u64 = at + 12;
            let content_len: u64 = raw.len() as u64 - content_off;
            if r0 < 1
                || r1 < 1
                || r2 < 1
                || r0 > content_len
                || r1 > content_len
                || r2 > content_len
            {
                return Err(Error::Corrupt);
            }
            let mut copy: Vec<u8> = Vec::with_capacity(raw.len());
            copy.extend_from_slice(raw);
            return Ok(Dict {
                id,
                raw: copy,
                content_off,
                has_tables: true,
                r0,
                r1,
                r2,
                huff_log: tmp_huff.log,
                huff_rows: tmp_huff.rows,
                ll: tmp_ll,
                of: tmp_of,
                ml: tmp_ml,
                seq_rows: tmp_rows,
            });
        }
        Ok(Dict::raw_content(raw))
    }
}

/// Owner copy of `d` for a decoder, encoder, or options value.
pub(crate) fn dict_copy(d: &Dict) -> Dict {
    let mut raw: Vec<u8> = Vec::with_capacity(d.raw.len());
    raw.extend_from_slice(&d.raw);
    let mut huff_rows: Vec<u16> = Vec::new();
    let mut seq_rows: Vec<u64> = Vec::new();
    if d.has_tables {
        let hlen: u64 = d.huff_rows.len() as u64;
        if hlen > 0 && hlen <= 2048 {
            ensure_zero_fill::<u16>(&mut huff_rows, hlen, &ZERO_U16_128);
            if huff_rows.len() as u64 >= hlen {
                let hs = &d.huff_rows[..hlen as usize];
                if hs.len() as u64 >= hlen {
                    rt::bytes::buf_copy(&mut huff_rows, 0, hs, 0, hlen);
                }
            }
        }
        if d.seq_rows.len() as u64 >= SEQ_TABLES_LEN {
            ensure_seq_tables(&mut seq_rows);
            if seq_rows.len() as u64 >= SEQ_TABLES_LEN {
                let ss = &d.seq_rows[..SEQ_TABLES_LEN as usize];
                if ss.len() as u64 >= SEQ_TABLES_LEN {
                    rt::bytes::buf_copy(&mut seq_rows, 0, ss, 0, SEQ_TABLES_LEN);
                }
            }
        }
    }
    Dict {
        id: d.id,
        raw,
        content_off: d.content_off,
        has_tables: d.has_tables,
        r0: d.r0,
        r1: d.r1,
        r2: d.r2,
        huff_log: d.huff_log,
        huff_rows,
        ll: d.ll,
        of: d.of,
        ml: d.ml,
        seq_rows,
    }
}

impl Dict {
    /// The content suffix of `d` as a view; the raw dictionary bytes stay alive in `d.raw`.
    #[inline]
    pub fn content(&self) -> &[u8] {
        let raw = &self.raw[..];
        &raw[self.content_off as usize..raw.len()]
    }
}

#[inline]
pub(crate) fn dict_content(d: &Dict) -> &[u8] {
    d.content()
}

/// A frame owns the decoder tables and repeated offsets. Resetting it keeps its buffers.
#[derive(Clone, Debug)]
pub(crate) struct FrameState {
    pub(crate) huff: Huff,
    pub(crate) ll: SeqTableMeta,
    pub(crate) of: SeqTableMeta,
    pub(crate) ml: SeqTableMeta,
    pub(crate) seq_rows: Vec<u64>,
    pub(crate) lits: Vec<u8>,
    pub(crate) r0: u64,
    pub(crate) r1: u64,
    pub(crate) r2: u64,
    pub(crate) start: u64,
    pub(crate) window: u64,
    pub(crate) wrap_end: u64,
    pub(crate) dict_mask: u8,
}

pub(crate) fn frame_state_new() -> FrameState {
    FrameState {
        huff: Huff {
            log: 0,
            rows: Vec::new(),
            rows2: Vec::new(),
            has_rows2: false,
        },
        ll: seq_meta_new(),
        of: seq_meta_new(),
        ml: seq_meta_new(),
        seq_rows: Vec::new(),
        lits: Vec::new(),
        r0: 1,
        r1: 4,
        r2: 8,
        start: 0,
        window: 0,
        wrap_end: 0,
        dict_mask: 0,
    }
}

/// Reusable decode tables and literal workspace for [[decompress_with_scratch_into]].
/// Keeping one scratch across frames avoids reallocating the Huffman, FSE and literal buffers.
/// Per-frame state is reset before every frame and after every error so nothing leaks across calls.
#[derive(Clone, Debug)]
pub struct DecompressScratch {
    pub(crate) frame: FrameState,
}

impl DecompressScratch {
    /// Creates an empty scratch workspace; its internal buffers grow on demand on the first frame.
    pub fn new() -> DecompressScratch {
        DecompressScratch {
            frame: frame_state_new(),
        }
    }
}

/// Reusable compression tables and block workspace for [[compress_with_scratch_into]],
/// [[compress_options_with_scratch_into]], and [[compress_with_scratch]]. Keeping one scratch
/// across frames avoids reallocating the hash,
/// literal, sequence and entropy buffers. Per-frame state is invalidated before every call so
/// nothing leaks across frames.
#[derive(Clone, Debug)]
pub struct CompressScratch {
    pub(crate) sc: CompScratch,
}

impl CompressScratch {
    /// Creates an empty compression scratch workspace; its internal buffers grow on demand.
    pub fn new() -> CompressScratch {
        CompressScratch {
            sc: comp_scratch_new(),
        }
    }
}

/// Resets the per-frame entropy and repeat-offset state for a new frame starting at `start` with
/// `window`, keeping the existing `buf` allocations so streaming decode allocates once.
pub(crate) fn frame_state_reset(f: &mut FrameState, start: u64, window: u64) {
    f.huff.log = 0;
    f.huff.has_rows2 = false;
    f.ll = seq_meta_new();
    f.of = seq_meta_new();
    f.ml = seq_meta_new();
    f.r0 = 1;
    f.r1 = 4;
    f.r2 = 8;
    f.start = start;
    f.window = window;
    f.wrap_end = 0;
    f.dict_mask = 0;
}

/// Compact 16-byte sequence record for the encoder's reusable flat buffer.
/// During LZ77 collection: `a = ll`, `b = ml`, `c = ov`.
/// During FSE emission (packed in place while histogramming):
/// `a = ll_extra | (ml_extra << 16)`, `b = ov_extra`, `c = lc | (oc << 6) | (mc << 11) | (lb << 17) | (mb << 22)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SeqCode {
    pub(crate) a: u32,
    pub(crate) b: u32,
    pub(crate) c: u32,
    pub(crate) pad: u32,
}

/// State of `CompScratch.heads` across consecutive blocks:
/// - `Zeroed`: newly allocated zeroed table; seed `0..start` only when `start > 0`.
/// - `Dirty`: stale entries from an unrelated frame or rebased slice; clear and re-seed `0..start`.
/// - `Warm`: rolling monotonic positions (`origin + pos + 1`) already populated for `0..start`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum HeadsPhase {
    Zeroed,
    Dirty,
    Warm,
}

/// Per-encoder storage, reused across blocks. The second hash buffer holds
/// 8-byte matches during ordinary search and chain links during dictionary
/// search. Only one search runs per block.
#[derive(Clone, Debug)]
pub(crate) struct CompScratch {
    pub(crate) heads: Vec<u32>,
    pub(crate) hash_log: u64,
    pub(crate) heads_phase: HeadsPhase,
    pub(crate) chain: Vec<u32>,
    pub(crate) lits: Vec<u8>,
    pub(crate) blk: Vec<u8>,
    pub(crate) sbuf: Vec<u8>,
    pub(crate) tmp: Vec<u8>,
    pub(crate) r0: u64,
    pub(crate) r1: u64,
    pub(crate) r2: u64,
    pub(crate) origin: u64,
    pub(crate) dirty_len: u64,
    pub(crate) seq_buf: Vec<SeqCode>,
    pub(crate) huff_pw: Vec<u64>,
    pub(crate) huff_pkgs: Vec<u16>,
    pub(crate) prev_huff_valid: bool,
    pub(crate) prev_huff_lens: Vec<u8>,
    pub(crate) prev_huff_codes: Vec<u32>,
    pub(crate) prev_fse_mask: u64,
    pub(crate) prev_fse_log: [u64; 3],
    pub(crate) prev_fse_size: [u64; 3],
    pub(crate) prev_fse_delta: Vec<u64>,
    pub(crate) prev_fse_occ: Vec<u16>,
    pub(crate) prev_fse_cost: Vec<u16>,
}

pub(crate) fn comp_scratch_new() -> CompScratch {
    CompScratch {
        heads: Vec::new(),
        hash_log: 0,
        heads_phase: HeadsPhase::Zeroed,
        chain: Vec::new(),
        lits: Vec::new(),
        blk: Vec::new(),
        sbuf: Vec::new(),
        tmp: Vec::new(),
        r0: 1,
        r1: 4,
        r2: 8,
        origin: 0,
        dirty_len: 0,
        seq_buf: Vec::new(),
        huff_pw: Vec::new(),
        huff_pkgs: Vec::new(),
        prev_huff_valid: false,
        prev_huff_lens: Vec::new(),
        prev_huff_codes: Vec::new(),
        prev_fse_mask: 0,
        prev_fse_log: [0u64; 3],
        prev_fse_size: [0u64; 3],
        prev_fse_delta: Vec::new(),
        prev_fse_occ: Vec::new(),
        prev_fse_cost: Vec::new(),
    }
}

pub(crate) fn zstd_grow_u8(b: &mut Vec<u8>, used: u64, new_cap: u64) {
    rt::grow_u8(b, used, new_cap)
}

#[inline]
pub(crate) const fn min_u64(a: u64, b: u64) -> u64 {
    if a < b { a } else { b }
}

#[inline]
pub(crate) fn max_u64(a: u64, b: u64) -> u64 {
    if a > b { a } else { b }
}

#[inline]
pub(crate) const fn log2(value: u64) -> u64 {
    if value <= 1 {
        0
    } else {
        63 - value.leading_zeros() as u64
    }
}

#[inline]
pub(crate) fn copy_slice_bytes(dst: &mut [u8], pos: u64, src: &[u8], from: u64, len: u64) {
    if pos > dst.len() as u64
        || len > (dst.len() as u64).wrapping_sub(pos)
        || from > src.len() as u64
        || len > (src.len() as u64).wrapping_sub(from)
    {
        return;
    }
    let mut k: u64 = 0;
    if len >= 8 {
        let lim = len.wrapping_sub(8);
        while k <= lim {
            store_u64_le(
                dst,
                pos.wrapping_add(k),
                load_u64_le(src, from.wrapping_add(k)),
            );
            k = k.wrapping_add(8);
        }
    }
    while k < len {
        dst[pos.wrapping_add(k) as usize] = src[from.wrapping_add(k) as usize];
        k = k.wrapping_add(1);
    }
}
