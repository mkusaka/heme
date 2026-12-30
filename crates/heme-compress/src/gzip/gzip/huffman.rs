//! `pkg/gzip/gzip/huffman.blood`.
use super::*;

/// A canonical Huffman code: length counts for the bit-by-bit cold path, the symbol order those
/// lengths imply, and a lookup table sized to the code's own longest length.
///
/// The table covers every code of `root_bits` bits or fewer with one lookup and reaches longer
/// codes through one subtable read. `root_bits` is `min(longest code, ROOT_BITS)`, so the tiny
/// code-length and distance alphabets (a few dozen symbols) build a 32- or 64-entry table instead
/// of a 1024-entry one; a sync-flushed stream rebuilds these tables for every block, and that is
/// where the difference shows. Buffers are reused through [[huffman_fill]], so a block costs no
/// allocation at all.
/// A root entry is (symbol << 8) | length; a long-code root entry is
/// (subtable_offset << 8) | 0x80 | extra_bits, and its subtable entry is (symbol << 8) | length.
#[derive(Clone, Debug)]
pub struct Huffman {
    pub counts: [u16; 16],
    pub symbols: Vec<u16>,
    pub codes: Vec<u32>,
    pub table: Vec<u32>,
    pub root_bits: u64,
}

pub(crate) fn huffman_empty() -> Huffman {
    Huffman {
        counts: [0u16; 16],
        symbols: Vec::new(),
        codes: Vec::new(),
        table: Vec::new(),
        root_bits: 0,
    }
}

/// Ensures `b` holds unique capacity of at least `new_cap` bytes, copying only `used` bytes and
/// exposing `new_cap` as `b.len()` so the caller can write into a single mutable slice and then
/// `truncate` back to the exact live length.
pub(crate) fn gzip_grow_u8(b: &mut Vec<u8>, used: u64, new_cap: u64) {
    rt::grow_u8(b, used, new_cap)
}

/// Writable slack appended past the fast loop's output stop (`4` literals + `511`-masked match +
/// `64`-byte unrolled `u8x32` wild copy = `579 <= 640`).
pub(crate) const FAST_SLACK: u64 = 640;

/// Packed `u32` Huffman entry tags.
/// - Lit/len: bit 31 = literal (`0x8000_0000 | (sym << 16) | len`);
///   bit 30+29 = subtable (`0x6000_0000 | (off << 8) | extra`);
///   bit 30+28 = invalid/unassigned (`0x5000_0000`);
///   bit 30 only = EOB (`0x4000_0000 | len`);
///   top two bits 00 = length (`(base << 16) | ((len + extra) << 8) | (extra << 4) | len`).
/// - Distance: bit 31 = 0 for `(base << 16) | ((len + extra) << 8) | (extra << 4) | len`;
///   bit 31 = 1 for subtable (`0x8000_0000 | (off << 8) | extra`, `extra >= 1`) or invalid (`0x8000_0000`).
pub(crate) const LIT_TAG_LITERAL: u32 = 0x8000_0000;

pub(crate) const LIT_TAG_SUB: u32 = 0x6000_0000;

pub(crate) const LIT_TAG_INVALID: u32 = 0x5000_0000;

pub(crate) const LIT_TAG_EOB: u32 = 0x4000_0000;

pub(crate) const DIST_TAG_INVALID: u32 = 0x8000_0000;

/// Validates a DEFLATE code-length vector and fills `h` in place, keeping its buffers.
pub(crate) fn huffman_fill(
    h: &mut Huffman,
    lengths: &[u8],
    alphabet: crate::deflate::Alphabet,
) -> Result<(), Error> {
    let (counts, used, max_len) =
        crate::deflate::kraft_counts(lengths, alphabet).map_err(|e| body_error(e))?;
    h.counts = counts;
    let mut offsets: [u16; 16] = [0u16; 16];
    for i in 1u64..15 {
        offsets[i.wrapping_add(1) as usize] = offsets[i as usize].wrapping_add(counts[i as usize]);
    }
    let used_u: u64 = used as u64;
    if (h.symbols.len() as u64) < used_u {
        {
            let spare__ = used_u.wrapping_sub(h.symbols.len() as u64);
            buf_reserve(&mut h.symbols, spare__)
        };
        while (h.symbols.len() as u64) < used_u {
            h.symbols.push(0);
        }
    } else if h.symbols.len() as u64 > used_u {
        h.symbols.truncate(used_u as usize);
    }
    if used_u > 0 {
        let syms = &mut h.symbols[..used_u as usize];
        for symbol in 0u64..lengths.len() as u64 {
            let len: u64 = lengths[symbol as usize] as u64;
            if len != 0 {
                syms[offsets[len as usize] as u64 as usize] = symbol as u16;
                offsets[len as usize] = offsets[len as usize].wrapping_add(1);
            }
        }
    }
    let incomplete: bool = used_u == 0 || (max_len == 1 && counts[1] == 1);
    let symbols = std::mem::take(&mut h.symbols);
    let syms_v = &symbols[..used_u as usize];
    build_lookup(
        h,
        syms_v,
        used_u,
        max_len,
        matches!(alphabet, crate::deflate::Alphabet::Distances),
        incomplete,
    );
    h.symbols = symbols;
    Ok(())
}

#[inline]
pub(crate) const fn pack_entry(sym: u32, len: u32, is_dist: bool) -> u32 {
    if is_dist {
        if sym > 29 {
            DIST_TAG_INVALID
        } else {
            let si: u64 = sym as u64;
            let ex: u32 = crate::deflate::DIST_EXTRA[si as usize] as u32;
            ((crate::deflate::DIST_BASE[si as usize] as u32) << 16u32)
                | (len.wrapping_add(ex) << 8u32)
                | (ex << 4u32)
                | len
        }
    } else if sym < 256 {
        LIT_TAG_LITERAL | (sym << 16u32) | len
    } else if sym == 256 {
        LIT_TAG_EOB | len
    } else if sym <= 285 {
        let li: u64 = sym.wrapping_sub(257) as u64;
        let ex: u32 = crate::deflate::LENGTH_EXTRA[li as usize] as u32;
        ((crate::deflate::LENGTH_BASE[li as usize] as u32) << 16u32)
            | (len.wrapping_add(ex) << 8u32)
            | (ex << 4u32)
            | len
    } else {
        LIT_TAG_INVALID
    }
}

/// Fills `h.table` with packed `u32` entries in place without reallocating once sized, walking
/// `syms` in canonical length order and skipping auxiliary stack arrays when `max_len <= bits`.
pub(crate) fn build_lookup(
    h: &mut Huffman,
    syms: &[u16],
    used: u64,
    max_len: u64,
    is_dist: bool,
    incomplete: bool,
) {
    let bits: u64 = if max_len == 0 {
        1
    } else if max_len < ROOT_BITS {
        max_len
    } else {
        ROOT_BITS
    };
    h.root_bits = bits;
    let root_size: u64 = 1u64.wrapping_shl(bits as u32);
    let invalid: u32 = if is_dist {
        DIST_TAG_INVALID
    } else {
        LIT_TAG_INVALID
    };
    if max_len <= bits {
        if (h.table.len() as u64) < root_size {
            {
                let spare__ = root_size.wrapping_sub(h.table.len() as u64);
                buf_reserve(&mut h.table, spare__)
            };
            while (h.table.len() as u64) < root_size {
                h.table.push(invalid);
            }
        }
        let tbl = &mut h.table[..root_size as usize];
        if incomplete {
            for i in 0u64..root_size {
                tbl[i as usize] = invalid;
            }
        }
        let mut code: u32 = 0;
        let mut si: u64 = 0;
        if used <= 288 && used <= syms.len() as u64 {
            for len in 1u64..16 {
                code <<= 1u32;
                let c: u64 = h.counts[len as usize] as u64;
                if c == 0 {
                    continue;
                }
                let step: u64 = 1u64.wrapping_shl(len as u32);
                for _k in 0u64..c {
                    if si >= used {
                        break;
                    }
                    let sym: u32 = syms[si as usize] as u32;
                    si = si.wrapping_add(1);
                    let entry: u32 = pack_entry(sym, len as u32, is_dist);
                    let mut idx: u64 = crate::deflate::reverse_bits(code, len) as u64;
                    code = code.wrapping_add(1);
                    while idx < root_size {
                        tbl[idx as usize] = entry;
                        idx = idx.wrapping_add(step);
                    }
                }
            }
        }
        return;
    }
    let root_mask: u64 = root_size.wrapping_sub(1);
    let mut codes: [u32; 288] = [0u32; 288];
    let mut root_max: [u8; 1024] = [0u8; 1024];
    let mut n_codes: u64 = 0;
    let mut code: u32 = 0;
    let mut si: u64 = 0;
    if used <= 288 && used <= syms.len() as u64 {
        for len in 1u64..16 {
            code <<= 1u32;
            let c: u64 = h.counts[len as usize] as u64;
            if c == 0 {
                continue;
            }
            for _k in 0u64..c {
                if si >= used {
                    break;
                }
                let sym: u32 = syms[si as usize] as u32;
                si = si.wrapping_add(1);
                let rev: u32 = crate::deflate::reverse_bits(code, len);
                code = code.wrapping_add(1);
                codes[n_codes as usize] = rev | ((len as u32) << 16u32) | (sym << 20u32);
                n_codes = n_codes.wrapping_add(1);
                if len > bits {
                    let r: u64 = rev as u64 & root_mask;
                    if len as u8 > root_max[r as usize] {
                        root_max[r as usize] = len as u8;
                    }
                }
            }
        }
    }
    let mut total_size: u64 = root_size;
    for i in 0u64..root_size {
        let longest: u64 = root_max[i as usize] as u64;
        if longest != 0 {
            total_size = total_size.wrapping_add(1u64 << (longest.wrapping_sub(bits) & 15));
        }
    }
    if (h.table.len() as u64) < total_size {
        {
            let spare__ = total_size.wrapping_sub(h.table.len() as u64);
            buf_reserve(&mut h.table, spare__)
        };
        while (h.table.len() as u64) < total_size {
            h.table.push(invalid);
        }
    }
    let tbl = &mut h.table[..total_size as usize];
    if incomplete {
        for i in 0u64..total_size {
            tbl[i as usize] = invalid;
        }
    }
    let mut cursor: u32 = root_size as u32;
    let sub_tag: u32 = if is_dist {
        DIST_TAG_INVALID
    } else {
        LIT_TAG_SUB
    };
    for i in 0u64..root_size {
        let longest: u64 = root_max[i as usize] as u64;
        if longest != 0 {
            let extra: u64 = longest.wrapping_sub(bits);
            tbl[i as usize] = sub_tag | (cursor << 8u32) | extra as u32;
            cursor = cursor.wrapping_add(1u32 << (extra as u32 & 15));
        }
    }
    for ci in 0u64..n_codes {
        let p: u32 = codes[ci as usize];
        let len_u32: u32 = (p >> 16u32) & 15;
        let len: u64 = len_u32 as u64;
        let rev: u64 = (p & 0xffff) as u64;
        let entry: u32 = pack_entry((p >> 20u32) & 0x1ff, len_u32, is_dist);
        if len <= bits {
            let step: u64 = 1u64.wrapping_shl(len as u32);
            let mut idx: u64 = rev;
            while idx < root_size {
                tbl[idx as usize] = entry;
                idx = idx.wrapping_add(step);
            }
        } else {
            let span: u32 = tbl[(rev & root_mask) as usize];
            let off: u64 = ((span >> 8u32) & 0xffff) as u64;
            let sub_end: u64 = off.wrapping_add(1u64.wrapping_shl((span & 15) as u64 as u32));
            let step: u64 = 1u64.wrapping_shl(len.wrapping_sub(bits) as u32);
            let mut idx: u64 = off.wrapping_add(rev.wrapping_shr(bits as u32));
            while idx < sub_end {
                tbl[idx as usize] = entry;
                idx = idx.wrapping_add(step);
            }
        }
    }
}

/// The canonical walk: one bit at a time in code-length order. Only the final symbols of a stream
/// reach it, where the fast loop stopped before the chunk tail or `max_out` boundary.
pub(crate) fn hdecode_slow(
    input: &[u8],
    bits: &mut crate::deflate::Bits,
    h: &Huffman,
) -> Result<Option<u16>, Error> {
    let mut code: u32 = 0;
    let mut first: u32 = 0;
    let mut index: u64 = 0;
    for len in 1u64..16 {
        if index >= h.symbols.len() as u64 {
            return Err(Error::Corrupt);
        }
        let bit: u64 = match take_bits(input, bits, 1) {
            Some(v) => v,
            None => return Ok(None),
        };
        code |= bit as u32;
        let count = h.counts[len as usize] as u32;
        if code >= first && code - first < count {
            return Ok(Some(h.symbols[(index + (code - first) as u64) as usize]));
        }
        index += count as u64;
        first = (first + count) << 1;
        code <<= 1;
    }
    Err(Error::Corrupt)
}

/// Canonical one-bit walk for the 1..=7-bit code-length alphabet, used when fewer than `cl_max`
/// bits remain in the current chunk.
pub(crate) fn cl_decode_slow(
    input: &[u8],
    bits: &mut crate::deflate::Bits,
    counts: [u16; 16],
    syms: [u8; 19],
    used: u64,
) -> Result<Option<u16>, Error> {
    let mut code: u32 = 0;
    let mut first: u32 = 0;
    let mut index: u64 = 0;
    for len in 1u64..8 {
        if index >= used {
            return Err(Error::Corrupt);
        }
        let bit: u64 = match take_bits(input, bits, 1) {
            Some(v) => v,
            None => return Ok(None),
        };
        code |= bit as u32;
        let count = counts[len as usize] as u32;
        if code >= first && code - first < count {
            return Ok(Some(syms[(index + (code - first) as u64) as usize] as u16));
        }
        index += count as u64;
        first = (first + count) << 1;
        code <<= 1;
    }
    Err(Error::Corrupt)
}

/// Reads the dynamic-block code lengths (RFC 1951 section 3.2.7) using a 128-entry stack precode
/// table (`<= 7` bits) and fills `lit` and `dist` in place with zero allocation. `.None` means the
/// chunk ran out mid-header without modifying `lit` or `dist`; the caller keeps its saved `Bits`
/// and retries on more input or fails `Error.Truncated` at EOF.
pub(crate) fn dynamic_tables(
    input: &[u8],
    bits: &mut crate::deflate::Bits,
    lit: &mut Huffman,
    dist: &mut Huffman,
) -> Result<Option<()>, Error> {
    let hlit: u64 = match take_bits(input, bits, 5) {
        Some(v) => v + 257,
        None => return Ok(None),
    };
    let hdist: u64 = match take_bits(input, bits, 5) {
        Some(v) => v + 1,
        None => return Ok(None),
    };
    if hlit > 286 || hdist > 30 {
        return Err(Error::Corrupt);
    }
    let hclen: u64 = match take_bits(input, bits, 4) {
        Some(v) => v + 4,
        None => return Ok(None),
    };
    let mut code_lengths: [u8; 19] = [0u8; 19];
    for i in 0u64..hclen {
        let v: u64 = match take_bits(input, bits, 3) {
            Some(x) => x,
            None => return Ok(None),
        };
        code_lengths[crate::deflate::CL_ORDER[i as usize] as u64 as usize] = v as u8;
    }
    let (cl_counts, cl_used, cl_max) =
        crate::deflate::kraft_counts(&code_lengths, crate::deflate::Alphabet::CodeLengths)
            .map_err(|e| body_error(e))?;
    if cl_max == 0 || cl_max > 7 {
        return Err(Error::Corrupt);
    }
    let mut cl_tbl: [u16; 128] = [0u16; 128];
    let mut cl_syms: [u8; 19] = [0u8; 19];
    let mut cl_off: [u16; 16] = [0u16; 16];
    let mut cl_next: [u32; 8] = [0u32; 8];
    let mut ccode: u32 = 0;
    for len in 1u64..8 {
        cl_off[(len + 1) as usize] = cl_off[len as usize] + cl_counts[len as usize];
        ccode = (ccode + cl_counts[(len - 1) as usize] as u32) << 1u32;
        cl_next[len as usize] = ccode;
    }
    let cl_size: u64 = 1u64 << cl_max;
    let cl_mask: u64 = cl_size - 1;
    for sym in 0u64..19 {
        let len: u64 = code_lengths[sym as usize] as u64;
        if len != 0 {
            cl_syms[cl_off[len as usize] as u64 as usize] = sym as u8;
            cl_off[len as usize] += 1;
            let fwd: u32 = cl_next[len as usize];
            cl_next[len as usize] = fwd + 1;
            let rev: u64 = crate::deflate::reverse_bits(fwd, len) as u64;
            let entry: u16 = ((sym << 4u64) | len) as u16;
            let step: u64 = 1u64 << len;
            let mut idx: u64 = rev;
            while idx < cl_size {
                cl_tbl[idx as usize] = entry;
                idx += step;
            }
        }
    }
    let total: u64 = hlit + hdist;
    let mut lengths: [u8; 316] = [0u8; 316];
    let mut count: u64 = 0;
    while count < total {
        refill(input, bits, 14);
        let symbol: u64 = if bits.count >= cl_max {
            let e: u64 = cl_tbl[(bits.buffer & cl_mask) as usize] as u64;
            let nb: u64 = e & 15;
            if nb == 0 {
                return Err(Error::Corrupt);
            }
            bits.buffer >>= nb;
            bits.count -= nb;
            e >> 4u64
        } else {
            match cl_decode_slow(input, bits, cl_counts, cl_syms, cl_used as u64)? {
                Some(s) => s as u64,
                None => return Ok(None),
            }
        };
        if symbol <= 15 {
            lengths[count as usize] = symbol as u8;
            count += 1;
            continue;
        }
        let remaining: u64 = total - count;
        if symbol == 16 {
            if count == 0 {
                return Err(Error::Corrupt);
            }
            let repeat: u64 = match take_bits(input, bits, 2) {
                Some(v) => v + 3,
                None => return Ok(None),
            };
            if repeat > remaining {
                return Err(Error::Corrupt);
            }
            let previous: u8 = lengths[(count - 1) as usize];
            for _k in 0u64..repeat {
                lengths[count as usize] = previous;
                count += 1;
            }
        } else if symbol == 17 {
            let repeat: u64 = match take_bits(input, bits, 3) {
                Some(v) => v + 3,
                None => return Ok(None),
            };
            if repeat > remaining {
                return Err(Error::Corrupt);
            }
            count += repeat;
        } else if symbol == 18 {
            let repeat: u64 = match take_bits(input, bits, 7) {
                Some(v) => v + 11,
                None => return Ok(None),
            };
            if repeat > remaining {
                return Err(Error::Corrupt);
            }
            count += repeat;
        } else {
            return Err(Error::Corrupt);
        }
    }
    if lengths[256] == 0 {
        return Err(Error::Corrupt);
    }
    huffman_fill(
        lit,
        &lengths[..hlit as usize],
        crate::deflate::Alphabet::Literals,
    )?;
    huffman_fill(
        dist,
        &lengths[hlit as usize..total as usize],
        crate::deflate::Alphabet::Distances,
    )?;
    Ok(Some(()))
}
