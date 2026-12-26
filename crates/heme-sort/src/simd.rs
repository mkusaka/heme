//! Byte comparisons on 32 and 64 byte blocks: bit `i` of a mask describes `block[i]`.
use heme_simd::{U8x32, U8x64};

#[inline(always)]
pub fn eq32(block: &[u8; 32], needle: u8) -> u32 {
    U8x32::from_array(*block).eq(needle).bitmask()
}

/// Blanks, tabs and newlines.
#[inline(always)]
pub fn blank32(block: &[u8; 32]) -> u32 {
    let v = U8x32::from_array(*block);
    (v.eq(b' ') | v.in_range(b'\t', b'\n')).bitmask()
}

/// Letters, digits, blanks, tabs and newlines.
#[inline(always)]
pub fn dictionary32(block: &[u8; 32]) -> u32 {
    let v = U8x32::from_array(*block);
    let letter = (v | U8x32::splat(0x20)).in_range(b'a', b'z');
    let blank = v.eq(b' ') | v.in_range(b'\t', b'\n');
    (letter | v.in_range(b'0', b'9') | blank).bitmask()
}

#[derive(Clone, Copy)]
pub struct Block(U8x64);

impl Block {
    #[inline(always)]
    pub fn load(block: &[u8; 64]) -> Block {
        Block(U8x64::from_array(*block))
    }
    #[inline(always)]
    pub fn eq(self, needle: u8) -> u64 {
        self.0.eq(needle).bitmask()
    }
}

/// The smallest byte of each lane seen so far.
#[derive(Clone, Copy)]
pub struct LaneMin(U8x64);

impl LaneMin {
    pub fn new() -> LaneMin {
        LaneMin(U8x64::splat(255))
    }
    #[inline(always)]
    pub fn add(&mut self, b: Block) {
        self.0 = self.0.min(b.0);
    }
    pub fn has_zero(self) -> bool {
        self.0.eq(0).any()
    }
}

/// The first `needle` in `data[lo..hi]`, or `hi`.
#[inline]
pub fn find(data: &[u8], lo: usize, hi: usize, needle: u8) -> usize {
    if lo >= hi {
        return hi;
    }
    if let Some(block) = data[lo..].first_chunk::<32>() {
        let mask = eq32(block, needle);
        if mask != 0 {
            return hi.min(lo + mask.trailing_zeros() as usize);
        }
        if hi - lo <= 32 {
            return hi;
        }
    }
    memchr::memchr(needle, &data[lo..hi]).map_or(hi, |i| lo + i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_match_a_scalar_search() {
        let data: [u8; 64] = std::array::from_fn(|i| b" \t\n\0a,\x0b\x08"[i * 5 % 8]);
        let scalar = |s: &[u8], f: &dyn Fn(u8) -> bool| {
            (0..s.len()).fold(0u64, |m, i| m | (u64::from(f(s[i])) << i))
        };
        let half = data.first_chunk::<32>().unwrap();
        for n in *b" \t\n\0a,z" {
            assert_eq!(Block::load(&data).eq(n), scalar(&data, &|b| b == n));
            assert_eq!(u64::from(eq32(half, n)), scalar(half, &|b| b == n));
        }
        let blank = scalar(half, &|b| matches!(b, b' ' | b'\t' | b'\n'));
        assert_eq!(u64::from(blank32(half)), blank);
        let mut min = LaneMin::new();
        min.add(Block::load(&[1; 64]));
        assert!(!min.has_zero());
        min.add(Block::load(&data));
        assert!(min.has_zero());
    }

    #[test]
    fn dictionary_masks_cover_every_byte() {
        for start in (0..=255u8).step_by(32) {
            let block: [u8; 32] = std::array::from_fn(|i| start + i as u8);
            let kept = |b: u8| matches!(b, b' ' | b'\t' | b'\n') || b.is_ascii_alphanumeric();
            let want = (0..32).fold(0, |m, i| m | (u32::from(kept(block[i])) << i));
            assert_eq!(dictionary32(&block), want, "from {start}");
        }
    }

    #[test]
    fn find_agrees_with_a_scalar_search() {
        let data: Vec<u8> = (0..300u32).map(|i| (i * 7 % 101) as u8).collect();
        for lo in [0, 5, 100, 250, 299] {
            for hi in [lo, lo + 1, lo + 30, 280, 300] {
                let (lo, hi) = (lo.min(hi), hi.min(300));
                let want = (lo..hi).find(|&i| data[i] == 3).unwrap_or(hi);
                assert_eq!(find(&data, lo, hi, 3), want);
            }
        }
    }
}
