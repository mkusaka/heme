//! Byte scanning over 64-byte blocks, used to find field boundaries.

/// Bit `i` is set when `block[i]` equals one of `set`.
#[cfg(target_arch = "aarch64")]
fn mask<const N: usize>(block: &[u8; 64], set: [u8; N]) -> u64 {
    use std::arch::aarch64::*;
    const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
    // SAFETY: NEON is part of the aarch64 baseline and every load stays in `block`.
    unsafe {
        let bits = vld1q_u8(BITS.as_ptr());
        let part = |i: usize| {
            let v = vld1q_u8(block.as_ptr().add(16 * i));
            let mut m = vdupq_n_u8(0);
            for b in set {
                m = vorrq_u8(m, vceqq_u8(v, vdupq_n_u8(b)));
            }
            vandq_u8(m, bits)
        };
        let ab = vpaddq_u8(part(0), part(1));
        let cd = vpaddq_u8(part(2), part(3));
        let all = vpaddq_u8(ab, cd);
        vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(all, all)))
    }
}

#[cfg(target_arch = "x86_64")]
fn mask<const N: usize>(block: &[u8; 64], set: [u8; N]) -> u64 {
    use std::arch::x86_64::*;
    let mut out = 0u64;
    for i in 0..4 {
        // SAFETY: SSE2 is part of the x86-64 baseline and the load stays in `block`.
        let m = unsafe {
            let v = _mm_loadu_si128(block.as_ptr().add(16 * i).cast());
            let mut m = _mm_setzero_si128();
            for b in set {
                m = _mm_or_si128(m, _mm_cmpeq_epi8(v, _mm_set1_epi8(b as i8)));
            }
            _mm_movemask_epi8(m)
        };
        out |= u64::from(m as u32) << (16 * i);
    }
    out
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
fn mask<const N: usize>(block: &[u8; 64], set: [u8; N]) -> u64 {
    let hit = |b: &u8| u64::from(set.contains(b));
    block
        .iter()
        .enumerate()
        .fold(0, |m, (i, b)| m | hit(b) << i)
}

/// Calls `f(start, mask, len)` for each block of `s` from `from`, until it returns false.
fn blocks<const N: usize>(
    s: &[u8],
    from: usize,
    set: [u8; N],
    mut f: impl FnMut(usize, u64, usize) -> bool,
) {
    let mut at = from;
    while at < s.len() {
        let rest = &s[at..];
        let (m, n) = match rest.first_chunk::<64>() {
            Some(b) => (mask(b, set), 64),
            None => {
                let mut b = [0; 64];
                b[..rest.len()].copy_from_slice(rest);
                (mask(&b, set) & ((1 << rest.len()) - 1), rest.len())
            }
        };
        if !f(at, m, n) {
            return;
        }
        at += n;
    }
}

/// Appends the runs of `s` between blanks, tabs and newlines, starting at `from`, until
/// `out` holds `want` spans. Returns where to resume, or `None` at the end.
pub fn words(s: &[u8], from: usize, want: usize, out: &mut Vec<(usize, usize)>) -> Option<usize> {
    let mut start = None;
    let mut resume = None;
    blocks(s, from, *b" \t\n", |base, blank, n| {
        let valid = if n == 64 { u64::MAX } else { (1 << n) - 1 };
        let word = !blank & valid;
        // Each set bit is a word start or a word end, alternately.
        let mut edges = (word ^ (word << 1 | u64::from(start.is_some()))) & valid;
        while edges != 0 {
            let at = base + edges.trailing_zeros() as usize;
            edges &= edges - 1;
            match start.take() {
                None => start = Some(at),
                Some(lo) => {
                    out.push((lo, at));
                    if out.len() >= want {
                        resume = Some(at);
                        return false;
                    }
                }
            }
        }
        true
    });
    if resume.is_none()
        && let Some(lo) = start
    {
        out.push((lo, s.len()));
    }
    resume
}

/// Like `words`, but every separator byte ends one field, which may be empty.
pub fn split<const N: usize>(
    s: &[u8],
    from: usize,
    set: [u8; N],
    want: usize,
    out: &mut Vec<(usize, usize)>,
) -> Option<usize> {
    let mut lo = from;
    let mut full = false;
    blocks(s, from, set, |base, mut m, _| {
        while m != 0 {
            let at = base + m.trailing_zeros() as usize;
            m &= m - 1;
            out.push((lo, at));
            lo = at + 1;
            if out.len() >= want {
                full = true;
                return false;
            }
        }
        true
    });
    if full {
        return Some(lo);
    }
    out.push((lo, s.len()));
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_simple_splitting() {
        let mut s = 7u64;
        for round in 0..4000 {
            let mut text = vec![];
            for _ in 0..round % 200 {
                s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                text.push(b"ab \t\n:c\xff"[(s >> 40) as usize % 8]);
            }
            let slices = |v: &[(usize, usize)]| {
                v.iter()
                    .map(|r| text[r.0..r.1].to_vec())
                    .collect::<Vec<_>>()
            };
            let want: Vec<_> = text
                .split(|b| b" \t\n".contains(b))
                .filter(|w| !w.is_empty())
                .map(<[u8]>::to_vec)
                .collect();
            for step in [1, 3, usize::MAX] {
                let (mut out, mut at) = (vec![], Some(0));
                while let Some(from) = at {
                    let n = out.len();
                    at = words(&text, from, n.saturating_add(step), &mut out);
                }
                assert_eq!(slices(&out), want);
                let (mut out, mut at) = (vec![], Some(0));
                while let Some(from) = at {
                    let n = out.len();
                    at = split(&text, from, *b":\n", n.saturating_add(step), &mut out);
                }
                let want: Vec<_> = text
                    .split(|b| b":\n".contains(b))
                    .map(<[u8]>::to_vec)
                    .collect();
                assert_eq!(slices(&out), want);
            }
        }
    }
}
