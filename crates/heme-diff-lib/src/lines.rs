//! `pkg/diff/lines.blood`.
use crate::*;

/// A file split into lines. `starts[i]` is line `i`'s first byte and `starts[n]` is the file's
/// length, so line `i` is `[starts[i], starts[i + 1])` and its trailing `\n`, when it has one, is
/// part of the line. A last line without a newline therefore stays different from the same text
/// with one, which is what `diff` reports.
#[derive(Clone, Debug)]
pub struct Lines {
    pub(crate) starts: Vec<u64>,
    /// Each line's word-wise FNV-1a hash: a filter, never the answer. `same` always confirms a
    /// match against the bytes, so a collision can cost work but can never make two lines equal.
    pub(crate) hashes: Vec<u64>,
}

impl Lines {
    #[inline(always)]
    pub fn len(&self) -> u64 {
        self.hashes.len() as u64
    }
}

/// Inline byte-slice equality with overlapping `u8x32` fast path for 33..64-byte lines
/// (covering typical source lines without an out-of-line call to `common_prefix_len_long`).
#[inline(always)]
pub(crate) fn bytes_eq_inline(a: &[u8], b: &[u8]) -> bool {
    let n = a.len() as u64;
    if n != b.len() as u64 {
        return false;
    }
    if n <= 32 {
        if n >= 8 {
            let d = (load_u64_le(a, 0) ^ load_u64_le(b, 0))
                | (load_u64_le(a, n.wrapping_sub(8)) ^ load_u64_le(b, n.wrapping_sub(8)));
            if d != 0 || n <= 16 {
                return d == 0;
            }
            return ((load_u64_le(a, 8) ^ load_u64_le(b, 8))
                | (load_u64_le(a, n.wrapping_sub(16)) ^ load_u64_le(b, n.wrapping_sub(16))))
                == 0;
        }
        if n >= 4 {
            return ((load_u32_le(a, 0) ^ load_u32_le(b, 0))
                | (load_u32_le(a, n.wrapping_sub(4)) ^ load_u32_le(b, n.wrapping_sub(4))))
                == 0;
        }
        if n == 0 {
            return true;
        }
        return ((a[0] ^ b[0])
            | (a[(n >> 1) as usize] ^ b[(n >> 1) as usize])
            | (a[n.wrapping_sub(1) as usize] ^ b[n.wrapping_sub(1) as usize]))
            == 0;
    }
    if n <= 64 {
        let m0 = !U8x32::load(a, 0).eq(U8x32::load(b, 0));
        let m1 = !U8x32::load(a, n.wrapping_sub(32) as usize)
            .eq(U8x32::load(b, n.wrapping_sub(32) as usize));
        return !(m0 | m1).any();
    }
    rt::bytes::common_prefix_len(a, b) == n
}

/// Byte-level equality for two lines whose hashes already match.
#[inline(always)]
pub(crate) fn same_bytes(l: &Lines, a: &[u8], i: u64, other: &Lines, b: &[u8], j: u64) -> bool {
    let sa = l.starts[i as usize];
    let ea = l.starts[(i + 1) as usize];
    let sb = other.starts[j as usize];
    let eb = other.starts[(j + 1) as usize];
    ea - sa == eb - sb
        && bytes_eq_inline(&a[sa as usize..ea as usize], &b[sb as usize..eb as usize])
}

impl Lines {
    /// Whether line `i` of `l` is byte-identical to line `j` of `other`.
    #[inline]
    pub fn same(&self, a: &[u8], i: u64, other: &Lines, b: &[u8], j: u64) -> bool {
        self.hashes[i as usize] == other.hashes[j as usize] && same_bytes(self, a, i, other, b, j)
    }
}

/// The 64-bit FNV-1a offset basis and prime, the one pair every line hash in this package uses.
pub const FNV_OFFSET: u64 = rt::hash::FNV_BASIS;

pub const FNV_PRIME: u64 = rt::hash::FNV_PRIME;

/// Fast word-wise filter hash with overlapping tail reads; `same` / `eq` always confirm bytes.
/// Uses a single multiplier constant (`HASH_MIX`) and a branch-lean 16..64-byte path to avoid
/// spilling constants in `hashed` / `split_lines`.
#[inline(always)]
pub(crate) fn hash_line(d: &[u8]) -> u64 {
    let n = d.len() as u64;
    let mut h: u64 = FNV_OFFSET ^ n;
    if n >= 16 {
        let mut i: u64 = 0;
        let limit = n.wrapping_sub(16);
        while i < limit {
            let a = load_u64_le(d, i);
            let b = load_u64_le(d, i.wrapping_add(8));
            h = (h ^ a ^ b.rotate_left(29 as u32)).wrapping_mul(HASH_MIX);
            i = i.wrapping_add(16);
        }
        let a = load_u64_le(d, limit);
        let b = load_u64_le(d, limit.wrapping_add(8));
        return (h ^ a ^ b.rotate_left(29 as u32)).wrapping_mul(HASH_MIX);
    }
    if n >= 8 {
        let a = load_u64_le(d, 0);
        let b = load_u64_le(d, n.wrapping_sub(8));
        return (h ^ a ^ b.rotate_left(29 as u32)).wrapping_mul(HASH_MIX);
    }
    if n >= 4 {
        let w = load_u32_le(d, 0) as u64 | ((load_u32_le(d, n.wrapping_sub(4)) as u64) << 32);
        return (h ^ w).wrapping_mul(HASH_MIX);
    }
    if n > 0 {
        let w = d[0] as u64
            | ((d[(n >> 1) as usize] as u64) << 8)
            | ((d[n.wrapping_sub(1) as usize] as u64) << 16);
        h = (h ^ w).wrapping_mul(HASH_MIX);
    }
    h
}

/// Estimates line count by sampling the first 16 KiB on large inputs instead of scanning twice.
#[inline]
pub(crate) fn estimate_lines(d: &[u8]) -> u64 {
    if d.len() >= 65536 {
        let sample = rt::bytes::count_byte(&d[..16384], b'\n');
        if sample == 0 {
            (d.len() as u64 >> 14).wrapping_add(16)
        } else {
            (d.len() as u64 >> 14)
                .wrapping_mul(sample.wrapping_add((sample >> 3)).wrapping_add(1))
                .wrapping_add(64)
        }
    } else {
        (d.len() as u64 >> 5).wrapping_add(2)
    }
}

/// `d` as lines with each line's hash: the [[Lines]] a diff runs on.
/// Advances whole SIMD blocks, consuming every set bit before the next
/// load; for long inputs sizes its buffers via `estimate_lines` (16 KiB
/// sample) to avoid scanning twice.
pub(crate) fn split_lines(d: &[u8]) -> Lines {
    let est = estimate_lines(d);
    let mut starts: Vec<u64> = Vec::with_capacity(est.wrapping_add(1) as usize);
    let mut hashes: Vec<u64> = Vec::with_capacity(est as usize);
    let mut from: u64 = 0;
    let mut base: u64 = 0;
    let nl = U8x32::splat(b'\n');
    if d.len() >= 64 {
        let limit = (d.len() as u64).wrapping_sub(64);
        while base <= limit {
            let w0_: &[_; 64] = rt::window(d, base);
            let m0 = U8x32::load(w0_, 0).eq(nl).bitmask() as u64;
            let m1 = U8x32::load(w0_, 32).eq(nl).bitmask() as u64;
            let mut mask = m0 | (m1 << 32);
            while mask != 0 {
                let end = base
                    .wrapping_add(mask.trailing_zeros() as u64)
                    .wrapping_add(1);
                starts.push(from);
                hashes.push(hash_line(&d[from as usize..end as usize]));
                from = end;
                mask &= mask.wrapping_sub(1);
            }
            base = base.wrapping_add(64);
        }
    }
    if (d.len() as u64).wrapping_sub(base) >= 32 {
        let mut mask = U8x32::load(d, base as usize).eq(nl).bitmask();
        while mask != 0 {
            let end = base
                .wrapping_add(mask.trailing_zeros() as u32 as u64)
                .wrapping_add(1);
            starts.push(from);
            hashes.push(hash_line(&d[from as usize..end as usize]));
            from = end;
            mask &= mask.wrapping_sub(1);
        }
        base = base.wrapping_add(32);
    }
    for i in base..d.len() as u64 {
        if d[i as usize] == b'\n' {
            starts.push(from);
            hashes.push(hash_line(&d[from as usize..i.wrapping_add(1) as usize]));
            from = i.wrapping_add(1);
        }
    }
    if from < d.len() as u64 {
        starts.push(from);
        hashes.push(hash_line(&d[from as usize..d.len()]));
    }
    starts.push(d.len() as u64);
    Lines { starts, hashes }
}

/// Line start offsets of `d` without computing hashes, for callers like `compare` and
/// `apply_unified`: line `i` is `[starts[i], starts[i + 1])` and `starts[n]` is `d.len`.
/// Samples the first 16 KiB on large inputs instead of scanning the full file twice.
pub(crate) fn split_starts(d: &[u8]) -> Vec<u64> {
    let mut starts: Vec<u64> = Vec::with_capacity(estimate_lines(d).wrapping_add(1) as usize);
    index_into(d, &mut starts);
    starts
}

#[inline(always)]
pub(crate) fn push_mask64(starts: &mut Vec<u64>, base: u64, raw: u64) {
    let mut mask = raw;
    while mask != 0 {
        starts.push(
            base.wrapping_add(mask.trailing_zeros() as u64)
                .wrapping_add(1),
        );
        mask &= mask.wrapping_sub(1);
    }
}

pub(crate) fn index_into(d: &[u8], starts: &mut Vec<u64>) {
    starts.clear();
    starts.push(0);
    let mut base: u64 = 0;
    let nl = U8x32::splat(b'\n');
    if d.len() >= 128 {
        let limit = (d.len() as u64).wrapping_sub(128);
        while base <= limit {
            let w1_: &[_; 128] = rt::window(d, base);
            let c0 = U8x32::load(w1_, 0).eq(nl);
            let c1 = U8x32::load(w1_, 32).eq(nl);
            let c2 = U8x32::load(w1_, 64).eq(nl);
            let c3 = U8x32::load(w1_, 96).eq(nl);
            if ((c0 | c1) | (c2 | c3)).any() {
                push_mask64(
                    starts,
                    base,
                    c0.bitmask() as u64 | ((c1.bitmask() as u64) << 32),
                );
                push_mask64(
                    starts,
                    base.wrapping_add(64),
                    c2.bitmask() as u64 | ((c3.bitmask() as u64) << 32),
                );
            }
            base = base.wrapping_add(128);
        }
    }
    if (d.len() as u64).wrapping_sub(base) >= 32 {
        let mut mask = U8x32::load(d, base as usize).eq(nl).bitmask();
        while mask != 0 {
            starts.push(
                base.wrapping_add(mask.trailing_zeros() as u32 as u64)
                    .wrapping_add(1),
            );
            mask &= mask.wrapping_sub(1);
        }
        base = base.wrapping_add(32);
    }
    if (d.len() as u64).wrapping_sub(base) >= 16 {
        let mut mask = U8x16::load(d, base as usize)
            .eq(U8x16::splat(b'\n'))
            .bitmask();
        while mask != 0 {
            starts.push(
                base.wrapping_add(mask.trailing_zeros() as u32 as u64)
                    .wrapping_add(1),
            );
            mask &= mask.wrapping_sub(1);
        }
        base = base.wrapping_add(16);
    }
    for i in base..d.len() as u64 {
        if d[i as usize] == b'\n' {
            starts.push(i.wrapping_add(1));
        }
    }
    if starts[(starts.len() as u64).wrapping_sub(1) as usize] < d.len() as u64 {
        starts.push(d.len() as u64);
    }
}

/// jsdiff has its own grouping rules but emits the same line bytes.
pub(crate) fn push_lines(
    out: &mut Bytes,
    d: &[u8],
    starts: &[u64],
    at: u64,
    len: u64,
    prefix: &str,
) {
    let mut w = Rows {
        done: 0,
        offset: 0,
        column: 0,
    };
    let _ = w.push(
        out,
        d,
        starts,
        at,
        at + len,
        prefix,
        Ink::Plain,
        Presentation {
            color: false,
            expand_tabs: false,
            initial_tab: false,
            suppress_blank_empty: false,
        },
        u64::MAX,
    );
}

/// Length of the longest byte-identical prefix of `a` and `b`.
#[inline(always)]
pub(crate) fn common_prefix_bytes(a: &[u8], b: &[u8]) -> u64 {
    rt::bytes::common_prefix_len(a, b)
}

/// Snaps a raw byte prefix length `p` back to the end of the last complete line (`\n`),
/// using SIMD `rfind_byte` for long prefixes so multi-megabyte single lines stay at memory speed.
#[inline(always)]
pub(crate) fn snap_prefix_line(a: &[u8], p: u64) -> u64 {
    if p == 0 || a[p.wrapping_sub(1) as usize] == b'\n' {
        return p;
    }
    if p >= 64 {
        return match rt::bytes::rfind_byte(&a[..p as usize], b'\n') {
            Some(idx) => idx.wrapping_add(1),
            None => 0,
        };
    }
    let mut i = p.wrapping_sub(1);
    let sub = &a[..i as usize];
    while i > 0 && sub[i.wrapping_sub(1) as usize] != b'\n' {
        i = i.wrapping_sub(1);
    }
    i
}

#[inline]
pub(crate) fn sum_u8x32(v: U8x32) -> u64 {
    let arr = v.to_array();
    let mut s: u64 = 0;
    for k in 0..32u64 {
        s = s.wrapping_add(arr[k as usize] as u64);
    }
    s
}

/// Returns `(p, nl)` where `p` is the longest byte-identical prefix of `a` and `b` and `nl` is the
/// exact number of `\n` bytes inside `a[0..p]`, computed in one 4x32-byte SIMD pass.
pub(crate) fn common_prefix_with_lines(a: &[u8], b: &[u8]) -> (u64, u64) {
    let n = (a.len() as u64).min(b.len() as u64);
    let sa = &a[..n as usize];
    let sb = &b[..n as usize];
    let mut at: u64 = 0;
    let mut lines: u64 = 0;
    let nl = U8x32::splat(b'\n');
    let zero = U8x32::splat(0);
    let one = U8x32::splat(1);
    if sa.len() as u64 == n && sb.len() as u64 == n {
        if n >= 128 {
            let limit = n.wrapping_sub(128);
            let mut acc = zero;
            let mut batch: u64 = 0;
            while at <= limit {
                let w2_: &[_; 128] = rt::window(sa, at);
                let a0 = U8x32::load(w2_, 0);
                let a1 = U8x32::load(w2_, 32);
                let a2 = U8x32::load(w2_, 64);
                let a3 = U8x32::load(w2_, 96);
                let w3_: &[_; 128] = rt::window(sb, at);
                let e0 = a0.eq(U8x32::load(w3_, 0)) & a1.eq(U8x32::load(w3_, 32));
                let e1 = a2.eq(U8x32::load(w3_, 64)) & a3.eq(U8x32::load(w3_, 96));
                if !(e0 & e1).all() {
                    break;
                }
                acc = acc + a0.eq(nl).select(one, zero) + a1.eq(nl).select(one, zero);
                acc = acc + a2.eq(nl).select(one, zero) + a3.eq(nl).select(one, zero);
                batch = batch.wrapping_add(1);
                if batch == 63 {
                    lines = lines.wrapping_add(sum_u8x32(acc));
                    acc = zero;
                    batch = 0;
                }
                at = at.wrapping_add(128);
            }
            if batch > 0 {
                lines = lines.wrapping_add(sum_u8x32(acc));
            }
        }
        while n.wrapping_sub(at) >= 32 {
            let va = U8x32::load(sa, at as usize);
            let diff = (!va.eq(U8x32::load(sb, at as usize))).bitmask();
            if diff != 0 {
                let k = diff.trailing_zeros() as u32 as u64;
                let keep = (diff & 0u32.wrapping_sub(diff)).wrapping_sub(1);
                return (
                    at.wrapping_add(k),
                    lines.wrapping_add((va.eq(nl).bitmask() & keep).count_ones() as u32 as u64),
                );
            }
            lines = lines.wrapping_add(va.eq(nl).bitmask().count_ones() as u32 as u64);
            at = at.wrapping_add(32);
        }
        while at < n && sa[at as usize] == sb[at as usize] {
            if sa[at as usize] == b'\n' {
                lines = lines.wrapping_add(1);
            }
            at = at.wrapping_add(1);
        }
    }
    (at, lines)
}

/// Length of the longest complete-line common suffix in bytes strictly after `pref_end`, using
/// 4x32-byte SIMD chunks without `u8x64`.
pub(crate) fn common_suffix_lines(a: &[u8], b: &[u8], pref_end: u64) -> u64 {
    let limit = (a.len() as u64)
        .wrapping_sub(pref_end)
        .min((b.len() as u64).wrapping_sub(pref_end));
    let sa = &a[(a.len() as u64).wrapping_sub(limit) as usize..a.len()];
    let sb = &b[(b.len() as u64).wrapping_sub(limit) as usize..b.len()];
    let mut pos = limit;
    if sa.len() as u64 == limit && sb.len() as u64 == limit {
        while pos >= 128 {
            let p = pos.wrapping_sub(128);
            let w4_: &[_; 128] = rt::window(sa, p);
            let w5_: &[_; 128] = rt::window(sb, p);
            let e0 = U8x32::load(w4_, 0).eq(U8x32::load(w5_, 0))
                & U8x32::load(w4_, 32).eq(U8x32::load(w5_, 32));
            let e1 = U8x32::load(w4_, 64).eq(U8x32::load(w5_, 64))
                & U8x32::load(w4_, 96).eq(U8x32::load(w5_, 96));
            if !(e0 & e1).all() {
                break;
            }
            pos = p;
        }
        while pos >= 32 {
            let p = pos.wrapping_sub(32);
            let diff = (!U8x32::load(sa, p as usize).eq(U8x32::load(sb, p as usize))).bitmask();
            if diff != 0 {
                pos = p.wrapping_add(32u64.wrapping_sub(diff.leading_zeros() as u32 as u64));
                break;
            }
            pos = p;
        }
        while pos > 0 && sa[pos.wrapping_sub(1) as usize] == sb[pos.wrapping_sub(1) as usize] {
            pos = pos.wrapping_sub(1);
        }
    }
    let s = limit.wrapping_sub(pos);
    if s == 0 {
        return 0;
    }
    let a_s = (a.len() as u64).wrapping_sub(s);
    let b_s = (b.len() as u64).wrapping_sub(s);
    if (a_s == 0 || a[a_s.wrapping_sub(1) as usize] == b'\n')
        && (b_s == 0 || b[b_s.wrapping_sub(1) as usize] == b'\n')
    {
        return s;
    }
    let nl = rt::bytes::find_byte(a, a_s, a.len() as u64, b'\n');
    if nl < a.len() as u64 {
        (a.len() as u64).wrapping_sub(nl.wrapping_add(1))
    } else {
        0
    }
}

/// Returns `(suf, nl)` where `suf` is the longest complete-line common suffix strictly after
/// `pref_end` and `nl` is the number of `\n` bytes inside `a[a.len - suf..a.len]`.
pub(crate) fn common_suffix_lines_counted(a: &[u8], b: &[u8], pref_end: u64) -> (u64, u64) {
    let limit = (a.len() as u64)
        .wrapping_sub(pref_end)
        .min((b.len() as u64).wrapping_sub(pref_end));
    let sa = &a[(a.len() as u64).wrapping_sub(limit) as usize..a.len()];
    let sb = &b[(b.len() as u64).wrapping_sub(limit) as usize..b.len()];
    let mut pos = limit;
    let mut lines: u64 = 0;
    let nl = U8x32::splat(b'\n');
    let zero = U8x32::splat(0);
    let one = U8x32::splat(1);
    if sa.len() as u64 == limit && sb.len() as u64 == limit {
        let mut acc = zero;
        let mut batch: u64 = 0;
        while pos >= 128 {
            let p = pos.wrapping_sub(128);
            let w6_: &[_; 128] = rt::window(sa, p);
            let a0 = U8x32::load(w6_, 0);
            let a1 = U8x32::load(w6_, 32);
            let a2 = U8x32::load(w6_, 64);
            let a3 = U8x32::load(w6_, 96);
            let w7_: &[_; 128] = rt::window(sb, p);
            let e0 = a0.eq(U8x32::load(w7_, 0)) & a1.eq(U8x32::load(w7_, 32));
            let e1 = a2.eq(U8x32::load(w7_, 64)) & a3.eq(U8x32::load(w7_, 96));
            if !(e0 & e1).all() {
                break;
            }
            acc = acc + a0.eq(nl).select(one, zero) + a1.eq(nl).select(one, zero);
            acc = acc + a2.eq(nl).select(one, zero) + a3.eq(nl).select(one, zero);
            batch = batch.wrapping_add(1);
            if batch == 63 {
                lines = lines.wrapping_add(sum_u8x32(acc));
                acc = zero;
                batch = 0;
            }
            pos = p;
        }
        if batch > 0 {
            lines = lines.wrapping_add(sum_u8x32(acc));
        }
        let mut stopped = false;
        while pos >= 32 {
            let p = pos.wrapping_sub(32);
            let va = U8x32::load(sa, p as usize);
            let diff = (!va.eq(U8x32::load(sb, p as usize))).bitmask();
            if diff != 0 {
                let lz = diff.leading_zeros() as u32 as u64;
                if lz > 0 {
                    let keep = 0xffff_ffffu32.wrapping_shl(32u64.wrapping_sub(lz) as u32);
                    lines =
                        lines.wrapping_add((va.eq(nl).bitmask() & keep).count_ones() as u32 as u64);
                }
                pos = p.wrapping_add(32u64.wrapping_sub(lz));
                stopped = true;
                break;
            }
            lines = lines.wrapping_add(va.eq(nl).bitmask().count_ones() as u32 as u64);
            pos = p;
        }
        if !stopped {
            while pos > 0 && sa[pos.wrapping_sub(1) as usize] == sb[pos.wrapping_sub(1) as usize] {
                pos = pos.wrapping_sub(1);
                if sa[pos as usize] == b'\n' {
                    lines = lines.wrapping_add(1);
                }
            }
        }
    }
    let s = limit.wrapping_sub(pos);
    if s == 0 {
        return (0, 0);
    }
    let a_s = (a.len() as u64).wrapping_sub(s);
    let b_s = (b.len() as u64).wrapping_sub(s);
    if (a_s == 0 || a[a_s.wrapping_sub(1) as usize] == b'\n')
        && (b_s == 0 || b[b_s.wrapping_sub(1) as usize] == b'\n')
    {
        return (s, lines);
    }
    let found = rt::bytes::find_byte(a, a_s, a.len() as u64, b'\n');
    if found < a.len() as u64 {
        (
            (a.len() as u64).wrapping_sub(found.wrapping_add(1)),
            lines.wrapping_sub(1),
        )
    } else {
        (0, 0)
    }
}

/// Walks back up to `context` complete lines before `pos` (where `pos == 0 || d[pos - 1] == '\n'`).
pub fn rewind_lines(d: &[u8], pos: u64, context: u64) -> u64 {
    if pos == 0 || context == 0 {
        return pos;
    }
    let mut at = pos;
    let mut left = context;
    while at > 0 && left > 0 {
        at = snap_prefix_line(d, at.wrapping_sub(1));
        left = left.wrapping_sub(1);
    }
    at
}

/// Advances up to `want` lines forward from `pos`, returning `(new_pos, moved)`.
pub(crate) fn advance_lines_lazy(d: &[u8], pos: u64, want: u64) -> (u64, u64) {
    let mut at = pos;
    let mut left = want;
    if left >= 4 && d.len() >= 64 {
        let nl = U8x32::splat(b'\n');
        let limit = (d.len() as u64).wrapping_sub(64);
        while at <= limit {
            let w8_: &[_; 64] = rt::window(d, at);
            let m0 = U8x32::load(w8_, 0).eq(nl).bitmask() as u64;
            let m1 = U8x32::load(w8_, 32).eq(nl).bitmask() as u64;
            let mask = m0 | (m1 << 32);
            let cnt = mask.count_ones() as u64;
            if cnt < left {
                left = left.wrapping_sub(cnt);
                at = at.wrapping_add(64);
            } else {
                let mut rem = mask;
                while left > 1 {
                    rem &= rem.wrapping_sub(1);
                    left = left.wrapping_sub(1);
                }
                return (
                    at.wrapping_add(rem.trailing_zeros() as u64).wrapping_add(1),
                    want,
                );
            }
        }
        if at == d.len() as u64 && at > pos && d[(d.len() as u64).wrapping_sub(1) as usize] != b'\n'
        {
            left = left.wrapping_sub(1);
        }
    }
    while at < d.len() as u64 && left > 0 {
        let nl = rt::bytes::find_byte(d, at, d.len() as u64, b'\n');
        at = if nl < d.len() as u64 {
            nl.wrapping_add(1)
        } else {
            d.len() as u64
        };
        left = left.wrapping_sub(1);
    }
    (at, want.wrapping_sub(left))
}

/// Advances up to `context` complete lines forward from `pos`.
pub fn advance_lines(d: &[u8], pos: u64, context: u64) -> u64 {
    advance_lines_lazy(d, pos, context).0
}

/// How many lines `d` splits into: its newlines, plus a last line that has none.
#[inline(always)]
pub fn line_count(d: &[u8]) -> u64 {
    if d.is_empty() {
        0
    } else if d[d.len() - 1] == b'\n' {
        rt::bytes::count_byte(d, b'\n')
    } else {
        rt::bytes::count_byte(d, b'\n') + 1
    }
}

/// Whether `d` looks binary: a NUL byte in its first 8 KiB, for the editor/library API.
pub fn is_binary(d: &[u8]) -> bool {
    let window = if d.len() < 8192 { d.len() as u64 } else { 8192 };
    rt::bytes::find_byte(d, 0, window, 0) < window
}

/// A complete-line view enclosing all byte changes and up to `context`
/// extra lines per side. `base` counts omitted lines (not bytes); `lead` and
/// `trail` count common lines kept inside the window before/after the change.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub(crate) start: u64,
    pub(crate) a_end: u64,
    pub(crate) b_end: u64,
    pub(crate) base: u64,
    pub(crate) lead: u64,
    pub(crate) trail: u64,
}

impl Window {
    /// First byte retained in each input.
    #[inline]
    pub fn start(self) -> u64 {
        self.start
    }
}

impl Window {
    /// End of the retained bytes in the first input.
    #[inline]
    pub fn a_end(self) -> u64 {
        self.a_end
    }
}

impl Window {
    /// End of the retained bytes in the second input.
    #[inline]
    pub fn b_end(self) -> u64 {
        self.b_end
    }
}

impl Window {
    /// Number of common lines before the retained window.
    #[inline]
    pub fn base(self) -> u64 {
        self.base
    }
}

pub(crate) fn window_from_bounds(
    a: &[u8],
    b: &[u8],
    raw_pref: u64,
    has_pl: bool,
    pref_lines: u64,
    context: u64,
) -> Window {
    let pref = snap_prefix_line(a, raw_pref);
    let suf = common_suffix_lines(a, b, pref);
    let start = rewind_lines(a, pref, context);
    let a_suf = a.len() as u64 - suf;
    let a_end = advance_lines(a, a_suf, context);
    let b_end = advance_lines(b, b.len() as u64 - suf, context);
    let lead = line_count(&a[start as usize..pref as usize]);
    let base = if has_pl {
        pref_lines - lead
    } else {
        rt::bytes::count_byte(&a[..start as usize], b'\n')
    };
    Window {
        start,
        a_end,
        b_end,
        base,
        lead,
        trail: line_count(&a[a_suf as usize..a_end as usize]),
    }
}

pub(crate) fn window_from_prefix(
    a: &[u8],
    b: &[u8],
    raw_pref: u64,
    pref_lines: u64,
    context: u64,
) -> Window {
    window_from_bounds(a, b, raw_pref, true, pref_lines, context)
}

pub(crate) fn window_from_raw(a: &[u8], b: &[u8], raw_pref: u64, context: u64) -> Window {
    window_from_bounds(a, b, raw_pref, false, 0, context)
}

pub fn window(a: &[u8], b: &[u8], context: u64) -> Window {
    let (raw_pref, pref_lines) = common_prefix_with_lines(a, b);
    window_from_prefix(a, b, raw_pref, pref_lines, context)
}
