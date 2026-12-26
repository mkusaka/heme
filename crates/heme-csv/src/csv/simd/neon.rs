use std::arch::aarch64::*;

/// 64 bytes.
#[derive(Clone, Copy)]
pub struct V64([uint8x16_t; 4]);

/// One byte per lane, all ones where a comparison held.
#[derive(Clone, Copy)]
pub struct M64([uint8x16_t; 4]);

const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

impl V64 {
    #[inline(always)]
    pub fn load(data: &[u8], at: usize) -> V64 {
        let block: &[u8; 64] = data[at..].first_chunk().expect("64 bytes");
        let p = block.as_ptr();
        // SAFETY: NEON is part of the aarch64 baseline, and the loads cover
        // exactly the 64 bytes of `block`.
        unsafe {
            V64([
                vld1q_u8(p),
                vld1q_u8(p.add(16)),
                vld1q_u8(p.add(32)),
                vld1q_u8(p.add(48)),
            ])
        }
    }

    #[inline(always)]
    pub fn store(self, out: &mut [u8], at: usize) {
        let block: &mut [u8; 64] = out[at..].first_chunk_mut().expect("64 bytes");
        let p = block.as_mut_ptr();
        // SAFETY: NEON is part of the aarch64 baseline, and the stores cover
        // exactly the 64 bytes of `block`.
        unsafe {
            vst1q_u8(p, self.0[0]);
            vst1q_u8(p.add(16), self.0[1]);
            vst1q_u8(p.add(32), self.0[2]);
            vst1q_u8(p.add(48), self.0[3]);
        }
    }

    #[inline(always)]
    pub fn eq(self, b: u8) -> M64 {
        // SAFETY: NEON is part of the aarch64 baseline; no memory is accessed.
        unsafe {
            let b = vdupq_n_u8(b);
            M64(self.0.map(|v| vceqq_u8(v, b)))
        }
    }

    /// Lanes smaller than `b`.
    #[inline(always)]
    pub fn below(self, b: u8) -> M64 {
        // SAFETY: NEON is part of the aarch64 baseline; no memory is accessed.
        unsafe {
            let b = vdupq_n_u8(b);
            M64(self.0.map(|v| vcltq_u8(v, b)))
        }
    }

    /// Turns every `from` into `to`.
    #[inline(always)]
    pub fn replace(self, from: u8, to: u8) -> V64 {
        // SAFETY: NEON is part of the aarch64 baseline; no memory is accessed.
        unsafe {
            let (from, to) = (vdupq_n_u8(from), vdupq_n_u8(to));
            V64(self.0.map(|v| vbslq_u8(vceqq_u8(v, from), to, v)))
        }
    }
}

impl std::ops::BitOr for M64 {
    type Output = M64;

    #[inline(always)]
    fn bitor(self, o: M64) -> M64 {
        // SAFETY: NEON is part of the aarch64 baseline; no memory is accessed.
        M64(std::array::from_fn(|i| unsafe {
            vorrq_u8(self.0[i], o.0[i])
        }))
    }
}

impl M64 {
    #[inline(always)]
    pub fn any(self) -> bool {
        let [a, b, c, d] = self.0;
        // SAFETY: NEON is part of the aarch64 baseline; no memory is accessed.
        unsafe { vmaxvq_u8(vorrq_u8(vorrq_u8(a, b), vorrq_u8(c, d))) != 0 }
    }

    #[inline(always)]
    pub fn count(self) -> usize {
        let [a, b, c, d] = self.0;
        // SAFETY: NEON is part of the aarch64 baseline; no memory is accessed.
        // A hit counts as -1, and there are at most 64.
        let sum = unsafe { vaddvq_u8(vaddq_u8(vaddq_u8(a, b), vaddq_u8(c, d))) };
        usize::from(sum.wrapping_neg())
    }

    #[inline(always)]
    pub fn bits(self) -> u64 {
        // SAFETY: NEON is part of the aarch64 baseline, and the only load reads
        // the 16 bytes of `BITS`.
        unsafe {
            let bits = vld1q_u8(BITS.as_ptr());
            let [a, b, c, d] = self.0.map(|m| vandq_u8(m, bits));
            let all = vpaddq_u8(vpaddq_u8(a, b), vpaddq_u8(c, d));
            vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(all, all)))
        }
    }
}

/// 16 bytes.
#[derive(Clone, Copy)]
pub struct V16(uint8x16_t);

/// Shuffle indices that move the selected ones of eight bytes to the front.
static COMPRESS: [[u8; 8]; 256] = {
    let mut table = [[0x80; 8]; 256];
    let mut mask = 0;
    while mask < 256 {
        let (mut lane, mut bit) = (0, 0);
        while bit < 8 {
            if mask >> bit & 1 != 0 {
                table[mask][lane] = bit as u8;
                lane += 1;
            }
            bit += 1;
        }
        mask += 1;
    }
    table
};

/// Shuffle indices that move bytes up by a number of lanes.
static SHIFT: [u8; 32] = {
    let mut table = [0x80; 32];
    let mut i = 0;
    while i < 16 {
        table[16 + i] = i as u8;
        i += 1;
    }
    table
};

impl V16 {
    #[inline(always)]
    pub fn load(data: &[u8], at: usize) -> V16 {
        let block: &[u8; 16] = data[at..].first_chunk().expect("16 bytes");
        // SAFETY: NEON is part of the aarch64 baseline, and the load covers
        // exactly the 16 bytes of `block`.
        V16(unsafe { vld1q_u8(block.as_ptr()) })
    }

    #[inline(always)]
    pub fn store(self, out: &mut [u8], at: usize) {
        let block: &mut [u8; 16] = out[at..].first_chunk_mut().expect("16 bytes");
        // SAFETY: NEON is part of the aarch64 baseline, and the store covers
        // exactly the 16 bytes of `block`.
        unsafe { vst1q_u8(block.as_mut_ptr(), self.0) }
    }

    /// The mask of lanes equal to `b`.
    #[inline(always)]
    pub fn eq(self, b: u8) -> u64 {
        // SAFETY: NEON is part of the aarch64 baseline, and the only load reads
        // the 16 bytes of `BITS`.
        unsafe {
            let m = vandq_u8(vceqq_u8(self.0, vdupq_n_u8(b)), vld1q_u8(BITS.as_ptr()));
            let m = vpaddq_u8(m, m);
            let m = vpaddq_u8(m, m);
            u64::from(vgetq_lane_u16::<0>(vreinterpretq_u16_u8(vpaddq_u8(m, m))))
        }
    }

    /// Moves the lanes selected by `keep` to the front; the rest is zero.
    #[inline(always)]
    pub fn compress(self, keep: u16) -> V16 {
        let (lo, hi) = (usize::from(keep & 0xff), usize::from(keep >> 8));
        let n = lo.count_ones() as usize;
        // SAFETY: NEON is part of the aarch64 baseline. The table rows hold 8
        // bytes, and `SHIFT` holds 16 bytes from `16 - n` on because `n <= 8`.
        unsafe {
            let ix_lo = vld1_u8(COMPRESS[lo].as_ptr());
            let ix_hi = vadd_u8(vld1_u8(COMPRESS[hi].as_ptr()), vdup_n_u8(8));
            let lo = vcombine_u8(vqtbl1_u8(self.0, ix_lo), vdup_n_u8(0));
            let hi = vcombine_u8(vqtbl1_u8(self.0, ix_hi), vdup_n_u8(0));
            let up = vld1q_u8(SHIFT.as_ptr().add(16 - n));
            V16(vorrq_u8(lo, vqtbl1q_u8(hi, up)))
        }
    }
}
