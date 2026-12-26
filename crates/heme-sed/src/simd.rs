//! 64 bytes compared at once: bit `i` of a mask describes byte `i` of the block.
use heme_simd::{HAS_SWIZZLE, U8x32, U8x64};

#[inline(always)]
pub fn eq(block: &[u8; 64], byte: u8) -> u64 {
    U8x64::from_array(*block).eq(byte).bitmask()
}

/// The bytes from `lo` to `lo + span`.
#[inline(always)]
pub fn range(block: &[u8; 64], lo: u8, span: u8) -> u64 {
    U8x64::from_array(*block).in_range(lo, lo + span).bitmask()
}

/// The same for half a block.
#[inline(always)]
pub fn range32(block: &[u8; 32], lo: u8, span: u8) -> u32 {
    U8x32::from_array(*block).in_range(lo, lo + span).bitmask()
}

/// Whether any byte `b` of the block has `b | fold == byte`.
#[inline(always)]
pub fn has(block: &[u8; 64], byte: u8, fold: u8) -> bool {
    (U8x64::from_array(*block) | U8x64::splat(fold))
        .eq(byte)
        .any()
}

/// Positions where both blocks match their own byte. The mask is only built for a hit.
#[inline(always)]
pub fn pair(a: &[u8; 64], b: &[u8; 64], bytes: [u8; 2], folds: [u8; 2]) -> u64 {
    let hits =
        |d: &[u8; 64], i: usize| (U8x64::from_array(*d) | U8x64::splat(folds[i])).eq(bytes[i]);
    let both = hits(a, 0) & hits(b, 1);
    if both.any() { both.bitmask() } else { 0 }
}

/// Replaces every byte by its entry in the table. Four registers of NEON are a table of 64 entries,
/// which `std.simd` has nothing for.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub fn translate(block: &mut [u8; 64], lut: &[u8; 256]) {
    use std::arch::aarch64::*;
    // SAFETY: the loads and stores cover the 256 bytes of `lut` and the 64 of `block`.
    unsafe {
        let part = |i: usize| vld1q_u8_x4(lut.as_ptr().add(64 * i));
        let parts = [part(0), part(1), part(2), part(3)];
        let step = vdupq_n_u8(64);
        for i in 0..4 {
            let p = block.as_mut_ptr().add(16 * i);
            let mut v = vld1q_u8(p);
            let mut out = vqtbl4q_u8(parts[0], v);
            // An index outside the 64 bytes of a part leaves the lane alone.
            for t in &parts[1..] {
                v = vsubq_u8(v, step);
                out = vqtbx4q_u8(out, *t, v);
            }
            vst1q_u8(p, out);
        }
    }
}

#[cfg(not(target_arch = "aarch64"))]
pub fn translate(block: &mut [u8; 64], lut: &[u8; 256]) {
    block.iter_mut().for_each(|b| *b = lut[usize::from(*b)]);
}

/// `low[b & 15] & high[b >> 4]`, the two-table lookup of an ASCII class. Without lookups every run
/// of its members is tested instead.
#[inline(always)]
pub fn class(block: &[u8; 64], class: &AsciiClass) -> u64 {
    const HIGH: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];
    if !HAS_SWIZZLE {
        let runs = class.ranges.iter();
        return runs.fold(0, |m, &(lo, span)| m | range(block, lo, span));
    }
    let v = U8x64::from_array(*block);
    let low = v.low_nibbles(U8x64::table(&class.low));
    let high = v.high_nibbles(U8x64::table(&HIGH));
    !(low & high).eq(0).bitmask()
}

/// A set of ASCII bytes, prepared for `class`.
pub struct AsciiClass {
    /// Bit `h` of entry `l` says whether byte `h << 4 | l` is a member.
    low: [u8; 16],
    /// The runs of members as `(first, length - 1)`.
    ranges: Vec<(u8, u8)>,
}

impl AsciiClass {
    /// `None` when the class holds a byte outside ASCII.
    pub fn new(table: &[bool; 256]) -> Option<Self> {
        if table[128..].contains(&true) {
            return None;
        }
        let mut low = [0; 16];
        let mut ranges: Vec<(u8, u8)> = vec![];
        for b in (0..128u8).filter(|b| table[usize::from(*b)]) {
            low[usize::from(b & 15)] |= 1 << (b >> 4);
            match ranges.last_mut() {
                Some((lo, span)) if *lo + *span + 1 == b => *span += 1,
                _ => ranges.push((b, 0)),
            }
        }
        Some(Self { low, ranges })
    }
}

/// The 64 bytes at `at`, when there are that many.
#[inline(always)]
pub fn block(data: &[u8], at: usize) -> Option<&[u8; 64]> {
    data.get(at..)?.first_chunk()
}

/// Applies `mask` to the block at `at`, which the end of the data may cut short or leave empty.
#[inline(always)]
pub fn mask_at(data: &[u8], at: usize, mask: impl Fn(&[u8; 64]) -> u64) -> u64 {
    if let Some(b) = block(data, at) {
        return mask(b);
    }
    let rest = data.get(at..).unwrap_or(b"");
    let mut b = [0; 64];
    b[..rest.len()].copy_from_slice(rest);
    mask(&b) & ((1 << rest.len()) - 1)
}

/// Calls `f` with every position of `byte` at or after `from`.
#[inline(always)]
pub fn each_byte(data: &[u8], from: usize, byte: u8, mut f: impl FnMut(usize)) {
    let mut at = from;
    while at < data.len() {
        let mut m = mask_at(data, at, |b| eq(b, byte));
        while m != 0 {
            // The only call, so that it is compiled into the loop.
            f(at + m.trailing_zeros() as usize);
            m &= m - 1;
        }
        at += 64;
    }
}

/// Appends `src[pos..pos + len]` to `dst` at `op` and returns the new end. Short pieces are
/// stored as whole 32-byte blocks, so `dst` needs slack behind the text and loses what was there.
#[inline(always)]
pub fn copy_wild(dst: &mut [u8], op: usize, src: &[u8], pos: usize, len: usize) -> usize {
    if len <= 32
        && let Some(s) = src.get(pos..pos + 32)
        && let Some(d) = dst.get_mut(op..op + 32)
    {
        d.copy_from_slice(s);
    } else if len <= 64
        && let Some(s) = src.get(pos..pos + 64)
        && let Some(d) = dst.get_mut(op..op + 64)
    {
        d.copy_from_slice(s);
    } else {
        dst[op..op + len].copy_from_slice(&src[pos..pos + len]);
    }
    op + len
}

/// A piece of replacement text, padded so that a short one is stored as one block.
pub struct Padded<'a> {
    text: &'a [u8],
    block: [u8; 32],
}

impl<'a> Padded<'a> {
    pub fn new(text: &'a [u8]) -> Self {
        let mut block = [0; 32];
        let n = text.len().min(32);
        block[..n].copy_from_slice(&text[..n]);
        Self { text, block }
    }

    /// Like `copy_wild` for this text.
    #[inline(always)]
    pub fn emit(&self, dst: &mut [u8], op: usize) -> usize {
        let len = self.text.len();
        if len <= 32
            && let Some(d) = dst.get_mut(op..op + 32)
        {
            d.copy_from_slice(&self.block);
        } else {
            dst[op..op + len].copy_from_slice(self.text);
        }
        op + len
    }
}

/// Copies `data` to `dst` while `emit(dst, op, start, end)` writes something else for every run
/// of class bytes. `from` is where the first run may start. Returns the length written.
#[inline(always)]
pub fn replace_runs(
    data: &[u8],
    from: usize,
    dst: &mut [u8],
    mask: impl Fn(&[u8; 64]) -> u64,
    mut emit: impl FnMut(&mut [u8], usize, usize, usize) -> usize,
) -> usize {
    let (mut at, mut kept, mut op) = (from, 0, 0);
    // Where the current run began, or `NONE`.
    const NONE: usize = usize::MAX;
    let mut start = NONE;
    // An empty block behind the data ends a run that reaches the end.
    while at < data.len() || start != NONE {
        let mut m = mask_at(data, at, &mask);
        loop {
            if start == NONE {
                if m == 0 {
                    break;
                }
                let bit = m.trailing_zeros();
                start = at + bit as usize;
                op = copy_wild(dst, op, data, kept, start - kept);
                // From here on, look for the first byte outside the run.
                m |= (1 << bit) - 1;
            }
            if m == !0 {
                break;
            }
            let bit = (!m).trailing_zeros();
            kept = at + bit as usize;
            op = emit(dst, op, start, kept);
            start = NONE;
            m &= !0 << bit;
        }
        at += 64;
    }
    copy_wild(dst, op, data, kept, data.len() - kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_agree_with_a_bytewise_test() {
        let mut table = [false; 256];
        for b in *b"\x00 09AZ_az~\x7f" {
            table[usize::from(b)] = true;
        }
        let ascii = AsciiClass::new(&table).unwrap();
        for shift in 0..=255u8 {
            let b: [u8; 64] =
                std::array::from_fn(|i| (i as u8).wrapping_mul(5).wrapping_add(shift));
            for i in 0..64 {
                let bit = |m: u64| m >> i & 1 != 0;
                assert_eq!(bit(eq(&b, 65)), b[i] == 65);
                assert_eq!(bit(range(&b, b'a', 25)), b[i].is_ascii_lowercase());
                assert_eq!(bit(range(&b, 200, 55)), b[i] >= 200);
                let half = range32(b.first_chunk().unwrap(), 200, 55);
                assert!(i >= 32 || (half >> i & 1 != 0) == (b[i] >= 200));
                assert_eq!(bit(class(&b, &ascii)), table[usize::from(b[i])]);
            }
        }
        let lut: [u8; 256] = std::array::from_fn(|i| (i as u8).wrapping_mul(7).wrapping_add(3));
        for first in [0, 64, 128, 192, 30] {
            let old: [u8; 64] = std::array::from_fn(|i| first + i as u8);
            let mut new = old;
            translate(&mut new, &lut);
            assert_eq!(new, old.map(|b| lut[usize::from(b)]));
        }
        table[200] = true;
        assert!(AsciiClass::new(&table).is_none());
    }

    #[test]
    fn runs_are_replaced_across_blocks() {
        for len in [0, 1, 5, 63, 64, 65, 128, 200] {
            for period in [1, 2, 3, 7, 64, 90, 300] {
                let data: Vec<u8> = (0..len)
                    .map(|i| if i / period % 2 == 0 { b'1' } else { b'x' })
                    .collect();
                let mut want = vec![];
                for run in data.chunk_by(|a, b| a == b) {
                    want.extend_from_slice(if run[0] == b'1' { b"<>" } else { run });
                }
                let mut dst = vec![0; 2 * len + 64];
                let text = Padded::new(b"<>");
                let n = replace_runs(
                    &data,
                    0,
                    &mut dst,
                    |b| range(b, b'0', 9),
                    |d, op, _, _| text.emit(d, op),
                );
                assert_eq!(&dst[..n], want, "{len} {period}");
            }
        }
    }
}
