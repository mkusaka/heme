use std::arch::x86_64::*;

/// 64 bytes.
#[derive(Clone, Copy)]
pub struct V64([__m128i; 4]);

/// One byte per lane, all ones where a comparison held.
#[derive(Clone, Copy)]
pub struct M64([__m128i; 4]);

impl V64 {
    #[inline(always)]
    pub fn load(data: &[u8], at: usize) -> V64 {
        let block: &[u8; 64] = data[at..].first_chunk().expect("64 bytes");
        let p = block.as_ptr();
        // SAFETY: SSE2 is part of the x86-64 baseline, and the unaligned loads
        // cover exactly the 64 bytes of `block`.
        V64(std::array::from_fn(|i| unsafe {
            _mm_loadu_si128(p.add(16 * i).cast())
        }))
    }

    #[inline(always)]
    pub fn store(self, out: &mut [u8], at: usize) {
        let block: &mut [u8; 64] = out[at..].first_chunk_mut().expect("64 bytes");
        let p = block.as_mut_ptr();
        for (i, v) in self.0.into_iter().enumerate() {
            // SAFETY: SSE2 is part of the x86-64 baseline, and the unaligned
            // stores cover exactly the 64 bytes of `block`.
            unsafe { _mm_storeu_si128(p.add(16 * i).cast(), v) }
        }
    }

    #[inline(always)]
    pub fn eq(self, b: u8) -> M64 {
        // SAFETY: SSE2 is part of the x86-64 baseline; no memory is accessed.
        unsafe {
            let b = _mm_set1_epi8(b as i8);
            M64(self.0.map(|v| _mm_cmpeq_epi8(v, b)))
        }
    }

    /// Lanes smaller than `b`.
    #[inline(always)]
    pub fn below(self, b: u8) -> M64 {
        // SAFETY: SSE2 is part of the x86-64 baseline; no memory is accessed.
        unsafe {
            // Flipping the top bits turns the signed comparison into an unsigned one.
            let top = _mm_set1_epi8(i8::MIN);
            let b = _mm_xor_si128(_mm_set1_epi8(b as i8), top);
            M64(self.0.map(|v| _mm_cmplt_epi8(_mm_xor_si128(v, top), b)))
        }
    }

    /// Turns every `from` into `to`.
    #[inline(always)]
    pub fn replace(self, from: u8, to: u8) -> V64 {
        let hits = self.eq(from);
        // SAFETY: SSE2 is part of the x86-64 baseline; no memory is accessed.
        V64(std::array::from_fn(|i| unsafe {
            let flip = _mm_set1_epi8((from ^ to) as i8);
            _mm_xor_si128(self.0[i], _mm_and_si128(hits.0[i], flip))
        }))
    }
}

impl std::ops::BitOr for M64 {
    type Output = M64;

    #[inline(always)]
    fn bitor(self, o: M64) -> M64 {
        // SAFETY: SSE2 is part of the x86-64 baseline; no memory is accessed.
        M64(std::array::from_fn(|i| unsafe {
            _mm_or_si128(self.0[i], o.0[i])
        }))
    }
}

impl M64 {
    #[inline(always)]
    pub fn any(self) -> bool {
        let [a, b, c, d] = self.0;
        // SAFETY: SSE2 is part of the x86-64 baseline; no memory is accessed.
        unsafe { _mm_movemask_epi8(_mm_or_si128(_mm_or_si128(a, b), _mm_or_si128(c, d))) != 0 }
    }

    #[inline(always)]
    pub fn count(self) -> usize {
        self.bits().count_ones() as usize
    }

    #[inline(always)]
    pub fn bits(self) -> u64 {
        // SAFETY: SSE2 is part of the x86-64 baseline; no memory is accessed.
        let lane = |i: usize| unsafe { u64::from(_mm_movemask_epi8(self.0[i]) as u32) << (16 * i) };
        lane(0) | lane(1) | lane(2) | lane(3)
    }
}

/// 16 bytes.
#[derive(Clone, Copy)]
pub struct V16(__m128i);

impl V16 {
    #[inline(always)]
    pub fn load(data: &[u8], at: usize) -> V16 {
        let block: &[u8; 16] = data[at..].first_chunk().expect("16 bytes");
        // SAFETY: SSE2 is part of the x86-64 baseline, and the unaligned load
        // covers exactly the 16 bytes of `block`.
        V16(unsafe { _mm_loadu_si128(block.as_ptr().cast()) })
    }

    #[inline(always)]
    pub fn store(self, out: &mut [u8], at: usize) {
        let block: &mut [u8; 16] = out[at..].first_chunk_mut().expect("16 bytes");
        // SAFETY: SSE2 is part of the x86-64 baseline, and the unaligned store
        // covers exactly the 16 bytes of `block`.
        unsafe { _mm_storeu_si128(block.as_mut_ptr().cast(), self.0) }
    }

    /// The mask of lanes equal to `b`.
    #[inline(always)]
    pub fn eq(self, b: u8) -> u64 {
        // SAFETY: SSE2 is part of the x86-64 baseline; no memory is accessed.
        unsafe {
            let m = _mm_cmpeq_epi8(self.0, _mm_set1_epi8(b as i8));
            u64::from(_mm_movemask_epi8(m) as u32)
        }
    }

    /// Moves the lanes selected by `keep` to the front; the rest is zero.
    /// Byte shuffles are not part of the x86-64 baseline.
    #[inline]
    pub fn compress(self, keep: u16) -> V16 {
        let (mut from, mut to) = ([0; 16], [0; 16]);
        self.store(&mut from, 0);
        let mut n = 0;
        for (i, b) in from.into_iter().enumerate() {
            to[n] = b;
            n += usize::from(keep >> i & 1);
            if n == 16 {
                break;
            }
        }
        to[n..].fill(0);
        V16::load(&to, 0)
    }
}
