//! `pkg/html/entity/syntax.blood`.
use crate::*;

pub(crate) const SYNTAX_ENTITY_COUNT: u64 = 200;

pub(crate) const SYNTAX_ENTITY_BYTES_LEN: u64 = 1508;

pub(crate) const SYNTAX_ENTITY_HASH_SHIFT: u32 = 9;

pub(crate) const SYNTAX_ENTITY_HASH_MASK: u64 = 511;

/// Packed names, decoded UTF-8 values, 1-byte-slot FNV-1a lookup table (`0` = empty,
/// `1..=SYNTAX_ENTITY_COUNT` = `index + 1`), and semicolon-less membership bitset (2,854 bytes).
#[derive(Clone, Debug)]
pub(crate) struct SyntaxEntities {
pub(crate) bytes: [u8; 1508],
pub(crate) offsets: [u16; 401],
pub(crate) hash: [u8; 512],
pub(crate) no_semi_bits: [u64; 4],
}

pub(crate) const fn has_syntax_scalar(value: &str) -> bool {
    // Const equivalent of decode_char and is_whitespace for valid entity strings.
    let bytes = value.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let first = bytes[at];
        if first < 128 { return true; }
        let width = if first < 224 { 2 } else if first < 240 { 3 } else { 4 };
        let mut c = (first & (0x7f >> width)) as u32;
        let end = at + width;
        at += 1;
        while at < end {
            c = (c << 6) | (bytes[at] & 63) as u32;
            at += 1;
        }
        if matches!(c, 133 | 160 | 5760 | 8192..=8202 | 8232 | 8233 | 8239 | 8287 | 12288 | 0xFEFF) {
            return true;
        }
    }
    false
}

impl SyntaxEntities {
pub(crate) const fn from_entities() -> SyntaxEntities {
let mut bytes: [u8; 1508] = [0u8; 1508];
let mut offsets: [u16; 401] = [0u16; 401];
let mut hash16: [u16; 512] = [0u16; 512];
let mut no_semi_bits: [u64; 4] = [0u64; 4];
let (count, at) = pack_entities_into(&mut bytes, &mut offsets, &mut no_semi_bits, &mut hash16, SYNTAX_ENTITY_HASH_SHIFT, SYNTAX_ENTITY_HASH_MASK, EntitySubset::Syntax);
assert!(count == SYNTAX_ENTITY_COUNT);
assert!(at == SYNTAX_ENTITY_BYTES_LEN);
let mut hash: [u8; 512] = [0u8; 512];
let mut i_next__: u64 = 0;
while i_next__ < hash16.len() as u64 {
let i = i_next__;
i_next__ += 1;

hash[i as usize] = hash16[i as usize] as u8;
}
SyntaxEntities { bytes, offsets, hash, no_semi_bits }
}
}

pub(crate) const SYNTAX_ENTITIES: SyntaxEntities = SyntaxEntities::from_entities();

pub(crate) const SYNTAX_ENTITY_BYTES: [u8; 1508] = SYNTAX_ENTITIES.bytes;

pub(crate) const SYNTAX_ENTITY_OFFSETS: [u16; 401] = SYNTAX_ENTITIES.offsets;

pub(crate) const SYNTAX_ENTITY_HASH: [u8; 512] = SYNTAX_ENTITIES.hash;

pub(crate) const SYNTAX_NO_SEMI_BITS: [u64; 4] = SYNTAX_ENTITIES.no_semi_bits;

#[derive(Clone, Copy, Debug)]
pub(crate) struct SyntaxEntityTable {
}

impl EntityTable for SyntaxEntityTable {
#[inline(always)]
fn len(&self) -> u64 {
SYNTAX_ENTITY_COUNT
}
#[inline(always)]
fn bytes_len(&self) -> u64 {
SYNTAX_ENTITY_BYTES.len() as u64
}
#[inline(always)]
fn byte(&self, i: u64) -> u8 {
SYNTAX_ENTITY_BYTES[i as usize]
}
#[inline(always)]
fn offset(&self, i: u64) -> u64 {
SYNTAX_ENTITY_OFFSETS[i as usize] as u64
}
#[inline(always)]
fn hash_shift(&self) -> u32 {
SYNTAX_ENTITY_HASH_SHIFT
}
#[inline(always)]
fn hash_mask(&self) -> u64 {
SYNTAX_ENTITY_HASH_MASK
}
#[inline(always)]
fn hash_entry(&self, slot: u64) -> u64 {
SYNTAX_ENTITY_HASH[slot as usize] as u64
}
#[inline(always)]
fn no_semi_words_len(&self) -> u64 {
SYNTAX_NO_SEMI_BITS.len() as u64
}
#[inline(always)]
fn no_semi_word(&self, word: u64) -> u64 {
SYNTAX_NO_SEMI_BITS[word as usize]
}
}

/// Appends `src` to `out` with numeric and syntax-relevant named character references decoded
/// under `context` and `unknown`, without tracking ampersand provenance.
pub(crate) fn decode_syntax_entities_into(src: &[u8], context: DecodeContext, unknown: UnknownEntity, out: &mut Bytes) {
let mode: UnknownEntityMode = match unknown {
UnknownEntity::Literal => UnknownEntityMode::Literal,
UnknownEntity::ReplacementCharacter => UnknownEntityMode::ReplacementCharacter,
};
let _ = decode_entities_with_into(&SyntaxEntityTable {  }, src, context, mode, out);
}

/// Appends `src` to `out` with numeric and syntax-relevant named character references decoded
/// under `context`, leaving `UnknownTerminated` spans verbatim. Returns `.Some(flags)` with one
/// byte per `&` appended to `out` (`1` for preserved `UnknownTerminated`, `0` otherwise) only when
/// at least one `UnknownTerminated` span appeared.
pub(crate) fn decode_syntax_entities_tracked_into(src: &[u8], context: DecodeContext, out: &mut Bytes) -> Option<Bytes> {
decode_entities_with_into(&SyntaxEntityTable {  }, src, context, UnknownEntityMode::TrackVerbatim, out)
}
