//! `pkg/git/oid.blood`.
use super::*;

/// Which object hash layout a repository or index uses: SHA-1 (20-byte OIDs, 40 hex chars) in a
/// standard repository, or SHA-256 (32-byte OIDs, 64 hex chars) under
/// `extensions.objectFormat = sha256`. `Auto` is a request for index auto-detection, never a
/// concrete object format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjectFormat {
    Auto,
    Sha1,
    Sha256,
}
rt::shown_piece!(ObjectFormat);
impl std::fmt::Display for ObjectFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ObjectFormat::Auto => f.write_str("ObjectFormat.Auto"),
            ObjectFormat::Sha1 => f.write_str("ObjectFormat.Sha1"),
            ObjectFormat::Sha256 => f.write_str("ObjectFormat.Sha256"),
        }
    }
}
impl rt::Hash for ObjectFormat {
    fn hash(&self) -> u64 {
        match self {
            ObjectFormat::Auto => {
                (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3)
            }
            ObjectFormat::Sha1 => {
                (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3)
            }
            ObjectFormat::Sha256 => {
                (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3)
            }
        }
    }
}

impl ObjectFormat {
    /// Raw digest width in bytes: `20` for SHA-1 (and `Auto` fallback), `32` for SHA-256.
    #[inline(always)]
    pub fn hash_len(self) -> u64 {
        if matches!(self, ObjectFormat::Sha256) {
            32
        } else {
            20
        }
    }
}

impl ObjectFormat {
    /// Hex digest length in ASCII characters: `40` for SHA-1, `64` for SHA-256.
    #[inline(always)]
    pub fn hex_len(self) -> u64 {
        if matches!(self, ObjectFormat::Sha256) {
            64
        } else {
            40
        }
    }
}

impl ObjectFormat {
    /// Bytes before an index entry's path: ten 32-bit stat words, one object name, and the 16-bit
    /// flags word — `62` under SHA-1 and `74` under SHA-256.
    #[inline(always)]
    pub fn entry_header(self) -> u64 {
        if matches!(self, ObjectFormat::Sha256) {
            74
        } else {
            62
        }
    }
}

impl ObjectFormat {
    /// Trailing checksum width of an index or packfile: `20` under SHA-1, `32` under SHA-256.
    #[inline(always)]
    pub fn checksum(self) -> u64 {
        if matches!(self, ObjectFormat::Sha256) {
            32
        } else {
            20
        }
    }
}

/// The four Git object types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjectKind {
    Blob,
    Tree,
    Commit,
    Tag,
}
rt::shown_piece!(ObjectKind);
impl std::fmt::Display for ObjectKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ObjectKind::Blob => f.write_str("ObjectKind.Blob"),
            ObjectKind::Tree => f.write_str("ObjectKind.Tree"),
            ObjectKind::Commit => f.write_str("ObjectKind.Commit"),
            ObjectKind::Tag => f.write_str("ObjectKind.Tag"),
        }
    }
}
impl rt::Hash for ObjectKind {
    fn hash(&self) -> u64 {
        match self {
            ObjectKind::Blob => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
            ObjectKind::Tree => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
            ObjectKind::Commit => {
                (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3)
            }
            ObjectKind::Tag => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
        }
    }
}

impl ObjectKind {
    /// Canonical lowercase Git header name for `kind`.
    pub fn name(self) -> Str {
        match self {
            ObjectKind::Blob => Str::lit("blob"),
            ObjectKind::Tree => Str::lit("tree"),
            ObjectKind::Commit => Str::lit("commit"),
            ObjectKind::Tag => Str::lit("tag"),
        }
    }
}

impl ObjectKind {
    /// Parses a Git object header type token (`"blob"`, `"tree"`, `"commit"`, `"tag"`).
    pub fn from_name(raw: &[u8]) -> Option<ObjectKind> {
        if rt::bytes::eq(raw, b"blob") {
            Some(ObjectKind::Blob)
        } else if rt::bytes::eq(raw, b"tree") {
            Some(ObjectKind::Tree)
        } else if rt::bytes::eq(raw, b"commit") {
            Some(ObjectKind::Commit)
        } else if rt::bytes::eq(raw, b"tag") {
            Some(ObjectKind::Tag)
        } else {
            None
        }
    }
}

impl ObjectKind {
    /// Packfile 3-bit object type number (1=commit, 2=tree, 3=blob, 4=tag).
    pub fn from_pack_type(code: u8) -> Option<ObjectKind> {
        match code {
            1 => Some(ObjectKind::Commit),
            2 => Some(ObjectKind::Tree),
            3 => Some(ObjectKind::Blob),
            4 => Some(ObjectKind::Tag),
            _ => None,
        }
    }
}

/// Fail-closed error enum for local Git operations (`git.object`, `git.pack`, `git.refs`,
/// `git.rev`, `git.diff`, `git.status`, and `git.open`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// No Git repository found at or above the start path.
    NotARepo,
    /// A `.git` pointer file or `commondir` file is malformed or names no directory.
    BadGitFile,
    /// An object ID has invalid length, non-hex characters, or mismatched format.
    InvalidOid,
    /// The requested object does not exist in loose storage or any loaded pack.
    ObjectNotFound,
    /// An abbreviated hex prefix matched more than one distinct object ID.
    AmbiguousPrefix,
    /// A loose object, tree, commit, or tag buffer is malformed at byte offset `at`.
    BadObject(u64),
    /// A `.pack` file or entry is malformed or truncated at byte offset `at`.
    BadPack(u64),
    /// A `.idx` pack index is malformed, truncated, or unsorted at byte offset `at`.
    BadPackIndex(u64),
    /// A pack delta stream is malformed or its base/result length mismatches at byte offset `at`.
    BadDelta(u64),
    /// Resolving a delta chain exceeded the configured depth ceiling.
    DeltaDepthExceeded,
    /// Resolving a delta chain encountered a cycle.
    DeltaCycle,
    /// An object's declared or inflated size exceeds the configured bound.
    ObjectTooLarge(u64),
    /// A verified SHA-1/SHA-256 checksum did not match.
    ChecksumMismatch,
    /// Zlib decompression failed (corrupt, truncated, or Adler-32 mismatch).
    DecompressFailed,
    /// A requested ref does not exist.
    RefNotFound,
    /// A ref name, loose ref file, or `packed-refs` line is invalid or unsafe.
    BadRef,
    /// Symbolic ref resolution exceeded the maximum hop count (cycle).
    RefLoop,
    /// A revision specifier could not be parsed or peeled to the expected type.
    BadRevSpec,
    /// A requested path was not found in a tree.
    PathNotFound,
    /// An unsupported repository, pack, or index version/format.
    UnsupportedFormat,
    /// An index parse or resolution error surfaced from `gitindex`.
    Index(crate::gitindex::Error),
}
rt::shown_piece!(Error);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotARepo => f.write_str("Error.NotARepo"),
            Error::BadGitFile => f.write_str("Error.BadGitFile"),
            Error::InvalidOid => f.write_str("Error.InvalidOid"),
            Error::ObjectNotFound => f.write_str("Error.ObjectNotFound"),
            Error::AmbiguousPrefix => f.write_str("Error.AmbiguousPrefix"),
            Error::BadObject(v0) => write!(f, "Error.BadObject {{ at: {} }}", v0),
            Error::BadPack(v0) => write!(f, "Error.BadPack {{ at: {} }}", v0),
            Error::BadPackIndex(v0) => write!(f, "Error.BadPackIndex {{ at: {} }}", v0),
            Error::BadDelta(v0) => write!(f, "Error.BadDelta {{ at: {} }}", v0),
            Error::DeltaDepthExceeded => f.write_str("Error.DeltaDepthExceeded"),
            Error::DeltaCycle => f.write_str("Error.DeltaCycle"),
            Error::ObjectTooLarge(v0) => write!(f, "Error.ObjectTooLarge {{ size: {} }}", v0),
            Error::ChecksumMismatch => f.write_str("Error.ChecksumMismatch"),
            Error::DecompressFailed => f.write_str("Error.DecompressFailed"),
            Error::RefNotFound => f.write_str("Error.RefNotFound"),
            Error::BadRef => f.write_str("Error.BadRef"),
            Error::RefLoop => f.write_str("Error.RefLoop"),
            Error::BadRevSpec => f.write_str("Error.BadRevSpec"),
            Error::PathNotFound => f.write_str("Error.PathNotFound"),
            Error::UnsupportedFormat => f.write_str("Error.UnsupportedFormat"),
            Error::Index(v0) => write!(f, "Error.Index {{ error: {} }}", rt::Shown(v0)),
        }
    }
}

/// A canonical Git object identifier (20-byte SHA-1 or 32-byte SHA-256).
/// Unused trailing bytes (`20..32` for SHA-1) are always zero so derived `Eq` and `Hash` are exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Oid {
    pub(crate) fmt: ObjectFormat,
    pub(crate) bytes: [u8; 32],
}
impl rt::Hash for Oid {
    fn hash(&self) -> u64 {
        ((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.fmt)).wrapping_mul(0x0000_0100_0000_01b3)
            ^ rt::Hash::hash(&self.bytes))
        .wrapping_mul(0x0000_0100_0000_01b3)
    }
}

rt::shown_piece!(Oid);
impl std::fmt::Display for Oid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        let len: u64 = self.raw_len();
        rt::enc::push_hex(&mut s, &self.bytes, len);
        f.write_str(&s)
    }
}

impl Oid {
    /// The all-zero null OID for `fmt` (never `Auto`; `Auto` normalizes to `Sha1`).
    pub fn zero(fmt: ObjectFormat) -> Oid {
        let concrete: ObjectFormat = if matches!(fmt, ObjectFormat::Sha256) {
            ObjectFormat::Sha256
        } else {
            ObjectFormat::Sha1
        };
        Oid {
            fmt: concrete,
            bytes: [0u8; 32],
        }
    }
}

impl Oid {
    /// Constructs a SHA-1 OID from its 20 raw digest bytes.
    pub fn from_sha1(raw: [u8; 20]) -> Oid {
        let mut out: [u8; 32] = [0u8; 32];
        for i in 0u64..20 {
            out[i as usize] = raw[i as usize];
        }
        Oid {
            fmt: ObjectFormat::Sha1,
            bytes: out,
        }
    }
}

impl Oid {
    /// Constructs a SHA-256 OID from its 32 raw digest bytes.
    pub fn from_sha256(raw: [u8; 32]) -> Oid {
        Oid {
            fmt: ObjectFormat::Sha256,
            bytes: raw,
        }
    }
}

impl Oid {
    /// Constructs an OID from raw bytes of the exact width required by `fmt`, or `None` on length mismatch.
    pub fn try_from_bytes(fmt: ObjectFormat, raw: &[u8]) -> Option<Oid> {
        let concrete: ObjectFormat = if matches!(fmt, ObjectFormat::Sha256) {
            ObjectFormat::Sha256
        } else {
            ObjectFormat::Sha1
        };
        let need: u64 = concrete.hash_len();
        if raw.len() as u64 != need {
            return None;
        }
        let mut out: [u8; 32] = [0u8; 32];
        for i in 0u64..need {
            out[i as usize] = raw[i as usize];
        }
        Some(Oid {
            fmt: concrete,
            bytes: out,
        })
    }
}

impl Oid {
    /// Constructs an OID from raw bytes of the exact width required by `fmt` (20 for SHA-1, 32 for SHA-256).
    pub fn from_bytes(fmt: ObjectFormat, raw: &[u8]) -> Result<Oid, Error> {
        let Some(id) = Oid::try_from_bytes(fmt, raw) else {
            return Err(Error::InvalidOid);
        };
        Ok(id)
    }
}

impl Oid {
    /// Parses a full hexadecimal OID (40 or 64 hex chars), returning `None` on invalid input.
    pub fn try_from_hex(hex: &[u8]) -> Option<Oid> {
        let fmt: ObjectFormat = if hex.len() == 40 {
            ObjectFormat::Sha1
        } else if hex.len() == 64 {
            ObjectFormat::Sha256
        } else {
            return None;
        };
        let mut out: [u8; 32] = [0u8; 32];
        let n: u64 = fmt.hash_len();
        for i in 0u64..n {
            let Some(hi) = rt::enc::hex_nibble(hex[(i * 2) as usize]) else {
                return None;
            };
            let Some(lo) = rt::enc::hex_nibble(hex[(i * 2 + 1) as usize]) else {
                return None;
            };
            out[i as usize] = (hi << 4u8) | lo;
        }
        Some(Oid { fmt, bytes: out })
    }
}

impl Oid {
    /// Parses a full hexadecimal OID (40 hex chars -> SHA-1, 64 hex chars -> SHA-256).
    pub fn from_hex(hex: &[u8]) -> Result<Oid, Error> {
        let Some(id) = Oid::try_from_hex(hex) else {
            return Err(Error::InvalidOid);
        };
        Ok(id)
    }
}

impl Oid {
    /// Parses a full hexadecimal OID from a string.
    pub fn parse(text: &str) -> Result<Oid, Error> {
        Oid::from_hex(text.as_bytes())
    }
}

impl Oid {
    /// The concrete object format of this OID (`Sha1` or `Sha256`).
    #[inline(always)]
    pub fn format(self) -> ObjectFormat {
        self.fmt
    }
}

impl Oid {
    /// Raw byte length (`20` or `32`).
    #[inline(always)]
    pub fn raw_len(self) -> u64 {
        self.fmt.hash_len()
    }
}

impl Oid {
    /// Returns raw byte `i` (`0 <= i < raw_len()`).
    #[inline(always)]
    pub fn byte(self, i: u64) -> u8 {
        assert!(i < 32);
        self.bytes[i as usize]
    }
}

impl Oid {
    /// Whether every byte of `id` is zero.
    pub fn is_zero(self) -> bool {
        let n: u64 = self.raw_len();
        for i in 0u64..n {
            if self.bytes[i as usize] != 0 {
                return false;
            }
        }
        true
    }
}

impl Oid {
    /// Lowercase hex string (40 or 64 chars).
    pub fn to_hex(self) -> Str {
        let mut s: Str = Str::new();
        rt::enc::push_hex(&mut s, &self.bytes, self.raw_len());
        s
    }
}

impl Oid {
    /// Lowercase abbreviated hex prefix of length `min(len, hex_len)`.
    pub fn short_hex(self, len: u64) -> Str {
        let full: Str = self.to_hex();
        let take: u64 = if len > full.len() as u64 {
            full.len() as u64
        } else {
            len
        };
        Str::from(&full[..take as usize])
    }
}

impl Oid {
    /// Lexicographic unsigned byte ordering over raw OID bytes.
    pub fn cmp(self, b: Oid) -> Ordering {
        let na: u64 = self.raw_len();
        let nb: u64 = b.raw_len();
        let m: u64 = if na < nb { na } else { nb };
        for i in 0u64..m {
            if self.bytes[i as usize] < b.bytes[i as usize] {
                return Ordering::Less;
            }
            if self.bytes[i as usize] > b.bytes[i as usize] {
                return Ordering::Greater;
            }
        }
        if na < nb {
            Ordering::Less
        } else if na > nb {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }
}

impl PartialOrd for Oid {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Oid {
    fn cmp(&self, other: &Self) -> Ordering {
        Oid::cmp(*self, *other)
    }
}

impl Oid {
    /// Whether `id`'s hex representation starts with `hex_prefix` (ASCII hex, case-insensitive).
    pub fn matches_prefix(self, hex_prefix: &[u8]) -> bool {
        let hex_max: u64 = self.fmt.hex_len();
        if hex_prefix.is_empty() || hex_prefix.len() as u64 > hex_max {
            return false;
        }
        let mut i: u64 = 0;
        while i < hex_prefix.len() as u64 {
            let Some(want) = rt::enc::hex_nibble(hex_prefix[i as usize]) else {
                return false;
            };
            let b: u8 = self.bytes[(i >> 1u64) as usize];
            let got: u8 = if (i & 1) == 0 { b >> 4u8 } else { b & 0x0F };
            if got != want {
                return false;
            }
            i += 1;
        }
        true
    }
}

impl Oid {
    /// Computes the Git object ID for `(kind, payload)` without copying `payload`:
    /// `hash("<kind> <payload.len>\0" || payload)` under SHA-1 or SHA-256.
    pub fn hash_object(fmt: ObjectFormat, kind: ObjectKind, payload: &[u8]) -> Oid {
        let mut hdr: Bytes = Bytes::with_capacity(32);
        rt::push_bytes(&mut hdr, kind.name().as_bytes());
        rt::push_byte(&mut hdr, b' ');
        rt::bytes::bytes_::push_u64(&mut hdr, payload.len() as u64);
        rt::push_byte(&mut hdr, 0);
        if matches!(fmt, ObjectFormat::Sha256) {
            let mut h: Sha256 = rt::Sha256::new();
            h.update(&hdr);
            h.update(payload);
            Oid::from_sha256(h.finish())
        } else {
            let mut h: Sha1 = rt::Sha1::new();
            h.update(&hdr);
            h.update(payload);
            Oid::from_sha1(h.finish())
        }
    }
}
