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

/// Newlines, and blanks, tabs and newlines, in one block.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub fn line_masks(block: &[u8; 64]) -> (u64, u64) {
    use std::arch::aarch64::*;
    const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
    // SAFETY: NEON is part of the aarch64 baseline and every load stays in `block`.
    unsafe {
        let bits = vld1q_u8(BITS.as_ptr());
        let part = |i: usize| {
            let v = vld1q_u8(block.as_ptr().add(16 * i));
            let nl = vceqq_u8(v, vdupq_n_u8(b'\n'));
            let blank = vorrq_u8(
                vceqq_u8(v, vdupq_n_u8(b' ')),
                vceqq_u8(v, vdupq_n_u8(b'\t')),
            );
            (vandq_u8(nl, bits), vandq_u8(vorrq_u8(nl, blank), bits))
        };
        let (a, b, c, d) = (part(0), part(1), part(2), part(3));
        let nl = vpaddq_u8(vpaddq_u8(a.0, b.0), vpaddq_u8(c.0, d.0));
        let blank = vpaddq_u8(vpaddq_u8(a.1, b.1), vpaddq_u8(c.1, d.1));
        let both = vreinterpretq_u64_u8(vpaddq_u8(nl, blank));
        (vgetq_lane_u64::<0>(both), vgetq_lane_u64::<1>(both))
    }
}

#[cfg(not(target_arch = "aarch64"))]
pub fn line_masks(block: &[u8; 64]) -> (u64, u64) {
    let nl = mask(block, *b"\n");
    (nl, nl | mask(block, *b" \t"))
}

/// Compares texts that are mostly short: a call to compare a few bytes costs more than the
/// comparison.
#[inline(always)]
pub fn same(a: &[u8], b: &[u8]) -> bool {
    fn word<const N: usize>(s: &[u8], at: usize) -> [u8; N] {
        *s[at..].first_chunk().expect("checked length")
    }
    let n = a.len();
    if n != b.len() {
        return false;
    }
    let long = |at| u64::from_le_bytes(word(a, at)) == u64::from_le_bytes(word(b, at));
    let half = |at| u32::from_le_bytes(word(a, at)) == u32::from_le_bytes(word(b, at));
    match n {
        0 => true,
        1..=3 => a[0] == b[0] && a[n / 2] == b[n / 2] && a[n - 1] == b[n - 1],
        4..=7 => half(0) && half(n - 4),
        8..=16 => long(0) && long(n - 8),
        _ => a == b,
    }
}

/// Copies `from` over `to`, which is as long, without a call if they are short.
#[inline(always)]
pub fn overwrite(to: &mut [u8], from: &[u8]) {
    fn put<const N: usize>(to: &mut [u8], from: &[u8], at: usize) {
        let b: [u8; N] = *from[at..].first_chunk().expect("checked length");
        *to[at..].first_chunk_mut().expect("same length") = b;
    }
    match from.len() {
        n @ 4..=8 => {
            put::<4>(to, from, 0);
            put::<4>(to, from, n - 4);
        }
        n @ 9..=16 => {
            put::<8>(to, from, 0);
            put::<8>(to, from, n - 8);
        }
        _ => to.copy_from_slice(from),
    }
}

/// Appends `s`. Text the size of a line is copied in blocks, the last of which overlaps the
/// one before, which spares a call for each line.
#[inline(always)]
pub fn append(out: &mut Vec<u8>, s: &[u8]) {
    const WIDE: usize = 32;
    let n = s.len();
    if !(WIDE..=4 * WIDE).contains(&n) {
        out.extend_from_slice(s);
        return;
    }
    out.reserve(n);
    // SAFETY: `s` has `n >= 32` bytes, `out` has room for as many after its length, and
    // they are separate allocations. Every block lies within those `n` bytes, and together
    // the blocks cover them.
    unsafe {
        let (from, to) = (s.as_ptr(), out.as_mut_ptr().add(out.len()));
        let mut at = 0;
        while at + WIDE < n {
            std::ptr::copy_nonoverlapping(from.add(at), to.add(at), WIDE);
            at += WIDE;
        }
        std::ptr::copy_nonoverlapping(from.add(n - WIDE), to.add(n - WIDE), WIDE);
        out.set_len(out.len() + n);
    }
}

/// One line of a buffer, with its words marked when the line fits in one block.
pub struct Line {
    at: usize,
    pub end: usize,
    starts: u64,
    /// Bytes that end a word, including everything past the line.
    stops: u64,
    fast: bool,
}

impl Line {
    /// Finds the line at `at`. `text` must end with a newline.
    #[inline(always)]
    pub fn new(text: &[u8], at: usize) -> Line {
        let rest = &text[at..];
        let mut from = 0;
        if let Some(block) = rest.first_chunk::<64>() {
            let (nl, blank) = line_masks(block);
            if nl != 0 {
                let n = nl.trailing_zeros();
                let inside = (1u64 << n) - 1;
                let word = !blank & inside;
                return Line {
                    at,
                    end: at + n as usize,
                    starts: word & !(word << 1),
                    stops: blank | !inside,
                    fast: true,
                };
            }
            from = 64;
        }
        let n = memchr::memchr(b'\n', &rest[from..]).map_or(rest.len(), |n| n + from);
        Line {
            at,
            end: at + n,
            starts: 0,
            stops: 0,
            fast: false,
        }
    }

    /// The `k`-th word, counted from 1, or an empty range.
    #[inline(always)]
    pub fn word(&self, text: &[u8], k: usize) -> (usize, usize) {
        if !self.fast {
            let (lo, hi) = nth_word(&text[self.at..self.end], k);
            return (self.at + lo, self.at + hi);
        }
        let mut s = self.starts;
        for _ in 1..k {
            s &= s.wrapping_sub(1);
        }
        if s == 0 {
            return (self.at, self.at);
        }
        let lo = s.trailing_zeros();
        let lo_at = self.at + lo as usize;
        (lo_at, lo_at + (self.stops >> lo).trailing_zeros() as usize)
    }
}

/// The `k`-th run of `s` between blanks, tabs and newlines, or an empty range. Earlier
/// runs are only counted.
pub fn nth_word(s: &[u8], k: usize) -> (usize, usize) {
    let (mut left, mut in_word) = (k, 0);
    let mut lo = None;
    let mut hi = s.len();
    blocks(s, 0, *b" \t\n", |base, blank, n| {
        let word = !blank & valid(n);
        let mut from = 0;
        if lo.is_none() {
            let mut starts = word & !(word << 1 | in_word);
            in_word = word >> 63;
            let here = starts.count_ones() as usize;
            if here < left {
                left -= here;
                return true;
            }
            for _ in 1..left {
                starts &= starts - 1;
            }
            from = starts.trailing_zeros();
            lo = Some(base + from as usize);
        }
        let stops = (blank & valid(n)) >> from << from;
        if stops == 0 {
            return true;
        }
        hi = base + stops.trailing_zeros() as usize;
        false
    });
    lo.map_or((0, 0), |lo| (lo, hi))
}

/// The `k`-th field of `s` between single separators, if there are that many.
pub fn nth_field(s: &[u8], sep: u8, k: usize) -> Option<(usize, usize)> {
    let mut left = k - 1;
    let mut lo = (left == 0).then_some(0);
    let mut hi = s.len();
    blocks(s, 0, [sep], |base, mut m, _| {
        if lo.is_none() {
            let here = m.count_ones() as usize;
            if here < left {
                left -= here;
                return true;
            }
            for _ in 1..left {
                m &= m - 1;
            }
            lo = Some(base + m.trailing_zeros() as usize + 1);
            m &= m - 1;
        }
        if m == 0 {
            return true;
        }
        hi = base + m.trailing_zeros() as usize;
        false
    });
    lo.map(|lo| (lo, hi))
}

/// Number of lines with at least one word, or with at least one byte unless `blanks`.
/// `text` must end with a newline.
pub fn count_nonempty(text: &[u8], blanks: bool) -> usize {
    let (mut n, mut seen) = (0, false);
    let mut at = 0;
    while let Some(block) = text[at..].first_chunk::<64>() {
        let (mut nl, blank) = line_masks(block);
        let word = !(if blanks { blank } else { nl });
        let mut from = 0;
        while nl != 0 {
            let to = nl.trailing_zeros();
            nl &= nl - 1;
            // Bits from..to of `word`.
            seen |= word >> from & ((1 << (to - from)) - 1) != 0;
            n += usize::from(seen);
            seen = false;
            from = to + 1;
        }
        seen |= from < 64 && word >> from != 0;
        at += 64;
    }
    for b in &text[at..] {
        match b {
            b'\n' => {
                n += usize::from(seen);
                seen = false;
            }
            b' ' | b'\t' if blanks => {}
            _ => seen = true,
        }
    }
    n
}

/// Positions of the matches of a needle that do not overlap, for text with many of them.
/// Whole blocks are compared with the first and the last byte of the needle at once.
pub struct Pairs<'a> {
    text: &'a [u8],
    needle: &'a [u8],
    base: usize,
    mask: u64,
    /// Next block, and the earliest position that is still allowed.
    at: usize,
    next: usize,
}

impl<'a> Pairs<'a> {
    pub fn new(text: &'a [u8], needle: &'a [u8]) -> Pairs<'a> {
        Pairs {
            text,
            needle,
            base: 0,
            mask: 0,
            at: 0,
            next: 0,
        }
    }

    fn load(&mut self) -> bool {
        let (first, last) = (self.needle[0], self.needle[self.needle.len() - 1]);
        let gap = self.needle.len() - 1;
        self.base = self.at;
        self.at += 64;
        let a = &self.text[self.base..];
        let Some(b) = a.get(gap..).filter(|b| !b.is_empty()) else {
            return false;
        };
        self.mask = match (a.first_chunk::<64>(), b.first_chunk::<64>()) {
            (Some(a), Some(b)) => mask(a, [first]) & mask(b, [last]),
            _ => {
                let pairs = a.iter().zip(b).take(64).enumerate();
                pairs.fold(0, |m, (i, (a, b))| {
                    m | u64::from(*a == first && *b == last) << i
                })
            }
        };
        true
    }
}

impl Iterator for Pairs<'_> {
    type Item = usize;

    #[inline]
    fn next(&mut self) -> Option<usize> {
        loop {
            while self.mask != 0 {
                let at = self.base + self.mask.trailing_zeros() as usize;
                self.mask &= self.mask - 1;
                let n = self.needle.len();
                if at >= self.next && (n <= 2 || same(&self.text[at..at + n], self.needle)) {
                    self.next = at + n;
                    return Some(at);
                }
            }
            if self.at >= self.text.len() || !self.load() {
                return None;
            }
        }
    }
}

/// The low `n` bits.
fn valid(n: usize) -> u64 {
    if n == 64 { u64::MAX } else { (1 << n) - 1 }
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
        let valid = valid(n);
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
            let colons: Vec<_> = text.split(|b| *b == b':').collect();
            for k in 1..=want.len() + 2 {
                let (lo, hi) = nth_word(&text, k);
                assert_eq!(text[lo..hi], *want.get(k - 1).map_or(&[][..], |w| w));
                let got = nth_field(&text, b':', k).map(|(lo, hi)| &text[lo..hi]);
                assert_eq!(got, colons.get(k - 1).copied());
            }
            text.push(b'\n');
            let (mut at, mut filled, mut worded) = (0, 0, 0);
            for l in text[..text.len() - 1].split(|b| *b == b'\n') {
                let line = Line::new(&text, at);
                assert_eq!(&text[at..line.end], l);
                let words: Vec<_> = l
                    .split(|b| b" \t".contains(b))
                    .filter(|w| !w.is_empty())
                    .collect();
                for k in 1..=words.len() + 1 {
                    let (lo, hi) = line.word(&text, k);
                    assert_eq!(text[lo..hi], **words.get(k - 1).unwrap_or(&&[][..]));
                }
                filled += usize::from(!l.is_empty());
                worded += usize::from(!words.is_empty());
                at = line.end + 1;
            }
            assert_eq!(at, text.len());
            assert_eq!(count_nonempty(&text, false), filled);
            assert_eq!(count_nonempty(&text, true), worded);
        }
    }

    #[test]
    fn appends_lines_of_every_length() {
        let text: Vec<u8> = (0..200).collect();
        let mut out = vec![];
        let mut want = vec![];
        for n in 0..=text.len() {
            append(&mut out, &text[..n]);
            want.extend_from_slice(&text[..n]);
        }
        assert_eq!(out, want);
    }

    #[test]
    fn finds_needles() {
        let mut s = 3u64;
        let mut rnd = || {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (s >> 40) as usize
        };
        for round in 0..3000 {
            let text: Vec<u8> = (0..round % 211).map(|_| b"aab\xe3"[rnd() % 4]).collect();
            for needle in [&b"a"[..], b"aa", b"ab", b"aba", b"aabaa", &[b'a'; 70]] {
                let want: Vec<_> = memchr::memmem::find_iter(&text, needle).collect();
                assert_eq!(Pairs::new(&text, needle).collect::<Vec<_>>(), want);
            }
        }
    }
}
