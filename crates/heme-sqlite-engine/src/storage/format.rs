use crate::*;

// Exact SQLite 3 on-disk primitives: the 100-byte database header, big-endian
// integers, the 1..9-byte varint, serial types, records, and overflow sizing.
// Every number below is quoted from the file format specification, not invented.
// Every read is bounds-checked: a corrupt file yields `Corrupt`, never an OOB trap.
pub const DB_HEADER_LEN: u64 = 100;

pub const DB_MAGIC_LEN: u64 = 16;

pub const MIN_PAGE_SIZE: u64 = 512;

pub const MAX_PAGE_SIZE: u64 = 65536;

/// The file format's floor on usable page bytes: 480 (page size minus reserved tail).
pub const MIN_USABLE_SIZE: u64 = 480;

pub const MAX_VARINT_LEN: u64 = 9;

pub const SERIAL_BLOB: u64 = 12;

pub const SERIAL_INT8: u64 = 1;

pub const SQLITE_TEXT_UTF8: u32 = 1;

pub const SQLITE_TEXT_UTF16LE: u32 = 2;

pub const SQLITE_TEXT_UTF16BE: u32 = 3;

/// `"SQLite format 3"` plus the terminating NUL, the first 16 bytes of page 1.
pub const DB_MAGIC: [u8; 16] = *b"SQLite format 3\x00";

/// Whether `[off, off+len)` lies inside `b`, with no wrap and no OOB.
#[inline]
pub fn span_ok(b: &[u8], off: u64, len: u64) -> bool {
    if off > b.len() as u64 {
        return false;
    }
    len <= b.len() as u64 - off
}

/// Big-endian `u16` at `at`; the file format is big-endian throughout.
#[inline]
pub fn be16(b: &[u8], at: u64) -> Result<u16, Error> {
    if !span_ok(b, at, 2) {
        return Err(Error::Corrupt);
    }
    Ok(load_u16_be(b, at))
}

/// Big-endian `u32` at `at`.
#[inline]
pub fn be32(b: &[u8], at: u64) -> Result<u32, Error> {
    if !span_ok(b, at, 4) {
        return Err(Error::Corrupt);
    }
    Ok(load_u32_be(b, at))
}

/// Big-endian `u64` at `at`.
#[inline]
pub fn be64(b: &[u8], at: u64) -> Result<u64, Error> {
    if !span_ok(b, at, 8) {
        return Err(Error::Corrupt);
    }
    Ok(load_u64_be(b, at))
}

/// Little-endian `u32` at `at`.
pub fn le32(b: &[u8], at: u64) -> Result<u32, Error> {
    if !span_ok(b, at, 4) {
        return Err(Error::Corrupt);
    }
    Ok(load_u32_le(b, at))
}

/// The fields of the 100-byte header this engine relies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DbHeader {
    pub page_size: u64,
    pub write_version: u8,
    pub read_version: u8,
    pub reserved: u8,
    pub change_counter: u32,
    pub page_count: u64,
    pub freelist_trunk: u32,
    pub freelist_pages: u32,
    pub schema_cookie: u32,
    pub schema_format: u32,
    pub text_encoding: u32,
    pub user_version: u32,
    pub application_id: u32,
}

pub fn magic_matches(page: &[u8]) -> bool {
    if (page.len() as u64) < DB_MAGIC_LEN {
        return false;
    }
    for i in 0..DB_MAGIC_LEN {
        if page[i as usize] != DB_MAGIC[i as usize] {
            return false;
        }
    }
    true
}

pub fn page_size_valid(ps: u64) -> bool {
    if ps < MIN_PAGE_SIZE || ps > MAX_PAGE_SIZE {
        return false;
    }
    if ps % 2 != 0 {
        return false;
    }
    let mut probe = MIN_PAGE_SIZE;
    while probe < ps {
        probe *= 2;
    }
    probe == ps
}

/// Validates and parses the 100-byte header that opens page 1.
pub fn parse_header(page1: &[u8]) -> Result<DbHeader, Error> {
    if (page1.len() as u64) < DB_HEADER_LEN {
        return Err(Error::Truncated);
    }
    if !magic_matches(page1) {
        return Err(Error::InvalidHeader);
    }
    let raw_ps = be16(page1, 16)? as u64;
    let ps: u64 = if raw_ps == 1 { MAX_PAGE_SIZE } else { raw_ps };
    if !page_size_valid(ps) {
        return Err(Error::InvalidHeader);
    }
    let reserved = page1[20] as u64;
    if reserved >= ps {
        return Err(Error::InvalidHeader);
    }
    // the file format never leaves fewer than 480 usable bytes on a page
    if ps - reserved < MIN_USABLE_SIZE {
        return Err(Error::InvalidHeader);
    }
    let encoding: u32 = be32(page1, 56)?;
    // this engine decodes UTF-8 text only; a UTF-16 database must be refused, not mis-read
    if encoding != SQLITE_TEXT_UTF8 && !(encoding == 0 && be32(page1, 44)? == 0) {
        return Err(Error::InvalidHeader);
    }
    if page1[18] != page1[19]
        || page1[18] < 1
        || page1[18] > 2
        || page1[21] != 64
        || page1[22] != 32
        || page1[23] != 32
        || be32(page1, 44)? > 4
    {
        return Err(Error::InvalidHeader);
    }
    Ok(DbHeader {
        page_size: ps,
        write_version: page1[18],
        read_version: page1[19],
        reserved: page1[20],
        change_counter: be32(page1, 24)?,
        page_count: if be32(page1, 24)? == be32(page1, 92)? {
            be32(page1, 28)? as u64
        } else {
            0
        },
        freelist_trunk: be32(page1, 32)?,
        freelist_pages: be32(page1, 36)?,
        schema_cookie: be32(page1, 40)?,
        schema_format: be32(page1, 44)?,
        text_encoding: encoding,
        user_version: be32(page1, 60)?,
        application_id: be32(page1, 68)?,
    })
}

/// Bytes of each page the b-tree may use (page size minus the reserved tail).
pub fn usable_size(h: DbHeader) -> u64 {
    h.page_size - h.reserved as u64
}

/// Decodes the 1..9-byte SQLite varint at `at`; returns `(value, next offset)`.
/// Eight groups of seven bits, then a ninth byte contributing all eight bits.
#[inline]
pub fn varint(b: &[u8], at: u64) -> Result<(u64, u64), Error> {
    let (v, next) = page_varint(b, at);
    if next == 0 {
        return Err(Error::Truncated);
    }
    Ok((v, next))
}

/// A short record shape, only for one-byte header lengths. Exact equality
/// covers every header byte and the logical size, never any body values.
/// Zero is not a valid signature. Local cells are at most 64 KiB.
#[inline]
pub fn short_shape(page: &[u8], base: u64, len: u64) -> u64 {
    if len < 8 || len > MAX_PAGE_SIZE {
        return 0;
    }
    let word = load_u64_le(page, base);
    let n = word & 255;
    if n == 0 || n > 6 {
        return 0;
    }
    (word & (u64::MAX >> (64 - n * 8))) | ((len - 1) << 48)
}

/// The on-disk byte length of one serial type; `10` and `11` are refused (reserved).
#[inline]
pub fn serial_len(t: u64) -> Result<u64, Error> {
    if t == 0 {
        Ok(0)
    } else if t <= 4 {
        Ok(t)
    } else if t == 5 {
        Ok(6)
    } else if t <= 7 {
        Ok(8)
    } else if t <= 9 {
        Ok(0)
    } else if t == 10 || t == 11 {
        Err(Error::Unsupported)
    } else {
        Ok((t - SERIAL_BLOB) / 2)
    }
}

/// Whether a serial type carries an integer (including the 0/1 constants).
pub fn serial_is_int(t: u64) -> bool {
    t >= SERIAL_INT8 && t <= 9 && t != 7
}

/// Whether a serial type carries text.
pub fn serial_is_text(t: u64) -> bool {
    t >= 13 && t % 2 == 1
}

/// Whether a serial type carries a blob.
pub fn serial_is_blob(t: u64) -> bool {
    t >= SERIAL_BLOB && t % 2 == 0
}

/// Body width of one single-byte SQLite serial type: the low nibble per serial
/// `0..=9` (0,1,2,3,4,6,8,8,0,0) and 12..=127 as two bytes per unit.
pub const SERIAL_FIXED_WIDTH_NIBBLES: u64 = 0x8864_3210;

/// Body width of one 1-byte SQLite serial type (`s < 0x80`, `s != 10`, `s != 11`).
#[inline(always)]
pub fn serial_width_1b(s: u8) -> u64 {
    if s >= 12 {
        s.wrapping_sub(12) as u64 >> 1u64
    } else {
        SERIAL_FIXED_WIDTH_NIBBLES.wrapping_shr(((s as u64) << 2u64) as u32) & 0xf
    }
}

/// Size of the record header, which always includes its own varint.
pub fn record_header_len(payload: &[u8]) -> Result<u64, Error> {
    let r = varint(payload, 0)?;
    Ok(r.0)
}

// Header validation is shared by readers that need offsets and by writers
// which only need the logical size of the stored row.
#[derive(Clone, Copy, Debug)]
pub struct SerialCursor {
    pub at: u64,
    pub len: u64,
    pub body: u64,
    pub total: u64,
}

impl SerialCursor {
    #[inline]
    pub fn open(payload: &[u8], total: u64) -> Result<SerialCursor, Error> {
        let (len, first) = varint(payload, 0)?;
        if len < first || len > payload.len() as u64 || len > total || len > 98_307 {
            return Err(Error::Corrupt);
        }
        Ok(SerialCursor {
            at: first,
            len,
            body: len,
            total,
        })
    }
}

impl SerialCursor {
    #[inline(always)]
    pub fn field(&mut self, hdr: &[u8]) -> Result<(u64, u64), Error> {
        let (serial, next) = varint(hdr, self.at)?;
        let width = serial_len(serial)?;
        if width > self.total - self.body {
            return Err(Error::Corrupt);
        }
        self.body += width;
        self.at = next;
        Ok((serial, width))
    }
}

impl SerialCursor {
    #[inline]
    pub fn finish(self) -> Result<(), Error> {
        if self.at == self.len && self.body != self.total {
            return Err(Error::Corrupt);
        };
        Ok(())
    }
}

/// An overflow prefix need contain only the header. Validate offsets against the
/// logical record length, never against the size of a partial page or the next cell.
/// Fast 1-byte-header, 1-byte-serial decode for `record_prefix`. Returns the
/// header length (`>= 1`) on success, or `0` (with `types`/`offs` cleared) on
/// any other shape or error so `SerialCursor` runs and preserves exact errors.
#[inline]
pub fn record_prefix_fast(
    payload: &[u8],
    total: u64,
    need: u64,
    types: &mut Vec<u64>,
    offs: &mut Vec<u64>,
) -> u64 {
    types.clear();
    offs.clear();
    let plen = payload.len() as u64;
    if plen == 0 || total > MAX_PAGE_SIZE {
        return 0;
    }
    let hb = payload[0];
    if hb == 0 || hb >= 0x80 {
        return 0;
    }
    let hlen = hb as u64;
    if hlen > plen || hlen > total {
        return 0;
    }
    let mut at = 1u64;
    let mut boff = hlen;
    let mut count = 0u64;
    while at < hlen && count < need {
        let s = payload[at as usize];
        if s >= 0x80 || s == 10 || s == 11 {
            types.clear();
            offs.clear();
            return 0;
        }
        let w = serial_width_1b(s);
        if w > total.wrapping_sub(boff) {
            types.clear();
            offs.clear();
            return 0;
        }
        types.push(s as u64);
        offs.push(boff);
        boff = boff.wrapping_add(w);
        at = at.wrapping_add(1);
        count = count.wrapping_add(1);
    }
    if at == hlen && boff != total {
        types.clear();
        offs.clear();
        return 0;
    }
    hlen
}

pub fn record_prefix(
    payload: &[u8],
    total: u64,
    need: u64,
    types: &mut Vec<u64>,
    offs: &mut Vec<u64>,
) -> Result<u64, Error> {
    let fast_len = record_prefix_fast(payload, total, need, types, offs);
    if fast_len != 0 {
        return Ok(fast_len);
    }
    let mut c = SerialCursor::open(payload, total)?;
    let hdr = &payload[..c.len as usize];
    while c.at < c.len && (types.len() as u64) < need {
        let off = c.body;
        let (serial, _) = c.field(hdr)?;
        types.push(serial);
        offs.push(off);
    }
    c.finish()?;
    Ok(c.len)
}

pub fn record_scan(
    payload: &[u8],
    need: u64,
    types: &mut Vec<u64>,
    offs: &mut Vec<u64>,
) -> Result<u64, Error> {
    record_prefix(payload, payload.len() as u64, need, types, offs)
}

/// Decodes an already-located 1-byte serial value (`s < 0x80`, `s != 10`, `s != 11`, `off + w <= payload.len`).
#[inline(always)]
pub fn decode_local_val_1b(payload: &[u8], s: u8, off: u64, w: u64, affinity: Affinity) -> Val {
    let v = if s == 0 {
        Val::Null
    } else if s == 7 {
        let f = f64::from_bits(decode_int(payload, off, 8) as u64);
        if f.is_nan() { Val::Null } else { Val::Real(f) }
    } else if s <= 6 {
        Val::Int(decode_int(payload, off, w))
    } else if s == 8 {
        Val::Int(0)
    } else if s == 9 {
        Val::Int(1)
    } else if s % 2 == 0 {
        Val::Blob {
            off: off as u32,
            len: w as u32,
        }
    } else {
        Val::Text {
            off: off as u32,
            len: w as u32,
        }
    };
    if matches!(affinity, Affinity::Real)
        && let Val::Int(n) = v
    {
        return Val::Real(n as f64);
    }
    v
}

/// Decode one 1-byte serial field without a cursor when the whole header shape
/// is one byte per serial. Only the target field and the bytes before it are
/// inspected; a missing trailing field, a multi-byte header/serial varint, a
/// reserved serial, or a failed length check returns `.None` so SerialCursor
/// runs and yields the exact value or error.
#[inline(always)]
pub fn decode_local_col_fast(payload: &[u8], column: u64, affinity: Affinity) -> Option<Val> {
    let plen = payload.len() as u64;
    if plen == 0 {
        return None;
    }
    let hb = payload[0];
    if hb == 0 || hb >= 0x80 {
        return None;
    }
    let hlen = hb as u64;
    if hlen > plen || column >= hlen - 1 {
        return None;
    }
    let mut at = 1u64;
    let mut boff = hlen;
    let mut i = 0u64;
    while i < column {
        let s = payload[at as usize];
        if s >= 0x80 || s == 10 || s == 11 {
            return None;
        }
        let w = serial_width_1b(s);
        if w > plen - boff {
            return None;
        }
        boff += w;
        at += 1;
        i += 1;
    }
    let s = payload[at as usize];
    if s >= 0x80 || s == 10 || s == 11 {
        return None;
    }
    let w = serial_width_1b(s);
    if w > plen - boff {
        return None;
    }
    if at + 1 == hlen && boff + w != plen {
        return None;
    }
    Some(decode_local_val_1b(payload, s, boff, w, affinity))
}

/// Decode one physical field with no offset vectors. Missing trailing fields
/// use the schema default; an explicit NULL stays NULL. Text/blob spans refer
/// to payload (literal defaults refer to the query's literal buffer).
#[inline]
pub fn decode_local_col(
    payload: &[u8],
    column: u64,
    affinity: Affinity,
    fallback: Val,
) -> Result<Val, Error> {
    if let Some(v) = decode_local_col_fast(payload, column, affinity) {
        return Ok(v);
    }
    let mut c = SerialCursor::open(payload, payload.len() as u64)?;
    let hdr = &payload[..c.len as usize];
    let mut i = 0u64;
    let mut value = fallback;
    while c.at < c.len && i <= column {
        let off = c.body;
        let (serial, _) = c.field(hdr)?;
        if i == column {
            value = val_from_serial(payload, serial, off)?;
        }
        i += 1;
    }
    c.finish()?;
    Ok(real_affinity(value, affinity))
}
