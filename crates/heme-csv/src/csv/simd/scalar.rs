/// 64 bytes.
#[derive(Clone, Copy)]
pub struct V64([u8; 64]);

/// The lanes for which a comparison held.
#[derive(Clone, Copy)]
pub struct M64(u64);

fn mask(v: &[u8], f: impl Fn(u8) -> bool) -> u64 {
    let bits = v.iter().enumerate();
    bits.fold(0, |m, (i, b)| m | u64::from(f(*b)) << i)
}

impl V64 {
    #[inline(always)]
    pub fn load(data: &[u8], at: usize) -> V64 {
        V64(*data[at..].first_chunk().expect("64 bytes"))
    }

    #[inline(always)]
    pub fn store(self, out: &mut [u8], at: usize) {
        out[at..at + 64].copy_from_slice(&self.0);
    }

    #[inline(always)]
    pub fn eq(self, b: u8) -> M64 {
        M64(mask(&self.0, |x| x == b))
    }

    /// Lanes smaller than `b`.
    #[inline(always)]
    pub fn below(self, b: u8) -> M64 {
        M64(mask(&self.0, |x| x < b))
    }

    /// Turns every `from` into `to`.
    #[inline(always)]
    pub fn replace(self, from: u8, to: u8) -> V64 {
        V64(self.0.map(|b| if b == from { to } else { b }))
    }
}

impl std::ops::BitOr for M64 {
    type Output = M64;

    #[inline(always)]
    fn bitor(self, o: M64) -> M64 {
        M64(self.0 | o.0)
    }
}

impl M64 {
    #[inline(always)]
    pub fn any(self) -> bool {
        self.0 != 0
    }

    #[inline(always)]
    pub fn count(self) -> usize {
        self.0.count_ones() as usize
    }

    #[inline(always)]
    pub fn bits(self) -> u64 {
        self.0
    }
}

/// 16 bytes.
#[derive(Clone, Copy)]
pub struct V16([u8; 16]);

impl V16 {
    #[inline(always)]
    pub fn load(data: &[u8], at: usize) -> V16 {
        V16(*data[at..].first_chunk().expect("16 bytes"))
    }

    #[inline(always)]
    pub fn store(self, out: &mut [u8], at: usize) {
        out[at..at + 16].copy_from_slice(&self.0);
    }

    /// The mask of lanes equal to `b`.
    #[inline(always)]
    pub fn eq(self, b: u8) -> u64 {
        mask(&self.0, |x| x == b)
    }

    /// Moves the lanes selected by `keep` to the front; the rest is zero.
    #[inline(always)]
    pub fn compress(self, keep: u16) -> V16 {
        let mut to = [0; 16];
        let kept = (0..16).filter(|i| keep >> i & 1 == 1);
        for (n, i) in kept.enumerate() {
            to[n] = self.0[i];
        }
        V16(to)
    }
}
