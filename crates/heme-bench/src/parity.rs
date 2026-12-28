//! `apps/bbench/parity.blood`.
use crate::*;

pub(crate) fn sift_down_spans(raw: &[u8], spans: &mut Vec<(u64, u64)>, start: u64, end: u64) {
let mut root: u64 = start;
loop {
let left: u64 = root * 2 + 1;
if left >= end {
break;
}
let mut swap_idx: u64 = root;
let s_swap: (u64, u64) = spans[swap_idx as usize];
let s_left: (u64, u64) = spans[left as usize];
if matches!(rt::bytes::cmp(&raw[s_swap.0 as usize..s_swap.1 as usize], &raw[s_left.0 as usize..s_left.1 as usize]), Ordering::Less) {
swap_idx = left;
}
let right: u64 = left + 1;
if right < end {
let s_cur: (u64, u64) = spans[swap_idx as usize];
let s_right: (u64, u64) = spans[right as usize];
if matches!(rt::bytes::cmp(&raw[s_cur.0 as usize..s_cur.1 as usize], &raw[s_right.0 as usize..s_right.1 as usize]), Ordering::Less) {
swap_idx = right;
}
}
if swap_idx == root {
break;
}
let tmp: (u64, u64) = spans[root as usize];
spans[root as usize] = spans[swap_idx as usize];
spans[swap_idx as usize] = tmp;
root = swap_idx;
}
}

pub(crate) fn heapsort_line_spans(raw: &[u8], spans: &mut Vec<(u64, u64)>) {
let n: u64 = spans.len() as u64;
if n <= 1 {
return;
}
let half: u64 = n / 2;
for step in 0..half {
let start: u64 = half - 1 - step;
sift_down_spans(raw, spans, start, n);
}
for step in 0..(n - 1) {
let end: u64 = n - 1 - step;
let tmp: (u64, u64) = spans[0];
spans[0] = spans[end as usize];
spans[end as usize] = tmp;
sift_down_spans(raw, spans, 0, end);
}
}

/// Streaming incremental digest state supporting both BLAKE3 and SHA-256.
#[derive(Debug)]
pub(crate) struct ParityHasher {
pub(crate) algo: ParityHash,
pub(crate) b3: Blake3,
pub(crate) s256: Sha256,
pub(crate) finished: bool,
}

/// Initializes a new streaming parity hasher for `algo`.
pub(crate) fn parity_hasher_new(algo: ParityHash) -> ParityHasher {
ParityHasher { algo, b3: rt::Blake3::new(), s256: rt::Sha256::new(), finished: false }
}

/// Feeds `data` into `h` (no-op after finish or on empty slice).
pub(crate) fn parity_hasher_update(h: &mut ParityHasher, data: &[u8]) {
if h.finished || data.is_empty() {
return;
}
match h.algo {
ParityHash::Blake3 => h.b3.update(data),
ParityHash::Sha256 => if !h.s256.is_wiped() {
h.s256.update(data);
},
}
}

#[derive(Debug)]
pub(crate) struct ParityAccum {
pub(crate) order: VerifyOrder,
pub(crate) hash: ParityHash,
pub(crate) hasher: ParityHasher,
pub(crate) sort_buf: Bytes,
pub(crate) total_bytes: u64,
}

pub(crate) fn parity_accum_new(order: VerifyOrder, hash: ParityHash) -> ParityAccum {
ParityAccum { order, hash, hasher: parity_hasher_new(hash), sort_buf: Bytes::new(), total_bytes: 0 }
}

pub(crate) fn parity_accum_push(acc: &mut ParityAccum, data: &[u8]) {
acc.total_bytes += data.len() as u64;
match acc.order {
VerifyOrder::Raw => parity_hasher_update(&mut acc.hasher, data),
VerifyOrder::SortedLines => rt::push_bytes(&mut acc.sort_buf, data),
}
}

pub(crate) fn parity_accum_finish(acc: &mut ParityAccum) -> (u64, [u8; 32]) {
let digest: [u8; 32] = match acc.order {
VerifyOrder::Raw => parity_hasher_finish(&mut acc.hasher),
VerifyOrder::SortedLines => hash_sorted_lines_with(&acc.sort_buf, acc.hash),
};
(acc.total_bytes, digest)
}

/// Finalizes `h` and returns its 32-byte digest (returns zeroes if already finished).
pub(crate) fn parity_hasher_finish(h: &mut ParityHasher) -> [u8; 32] {
if h.finished {
return [0u8; 32];
}
h.finished = true;
match h.algo {
ParityHash::Blake3 => h.b3.finish(),
ParityHash::Sha256 => if !h.s256.is_wiped() {
h.s256.finish()
} else {
[0u8; 32]
},
}
}

/// Computes the one-shot 32-byte digest of `raw` using `algo`.
pub(crate) fn hash_bytes_with(raw: &[u8], algo: ParityHash) -> [u8; 32] {
match algo {
ParityHash::Blake3 => rt::hash::blake3(raw),
ParityHash::Sha256 => rt::crypto::sha256(raw),
}
}

/// Validates an exact 64-character hexadecimal digest string (256-bit, matching BLAKE3 and
/// SHA-256) and normalizes ASCII hex digits to lowercase.
pub(crate) fn normalize_hex_digest(raw: &str) -> Option<Str> {
if raw.len() != 64 {
return None;
}
let mut out: Bytes = Bytes::with_capacity(64);
for i in 0..64u64 {
let b: u8 = raw.as_bytes()[i as usize];
if b >= b'0' && b <= b'9' {
rt::push_byte(&mut out, b);
} else if b >= b'a' && b <= b'f' {
rt::push_byte(&mut out, b);
} else if b >= b'A' && b <= b'F' {
rt::push_byte(&mut out, b + 32);
} else {
return None;
}
}
Some(rt::text::from_utf8_lossy(&out))
}

/// Computes the digest of `raw` using `algo` after sorting `\n`-delimited lines byte-lexicographically,
/// preserving exact trailing-newline presence so an already-sorted input hashes identically to
/// `hash_bytes_with(raw, algo)`.
pub(crate) fn hash_sorted_lines_with(raw: &[u8], algo: ParityHash) -> [u8; 32] {
let n: u64 = raw.len() as u64;
if n == 0 {
return hash_bytes_with(b"", algo);
}
let trailing_nl: bool = raw[(n - 1) as usize] == b'\n';
let limit: u64 = if trailing_nl {
n - 1
} else {
n
};
let mut spans: Vec<(u64, u64)> = Vec::new();
let mut cur: u64 = 0;
loop {
let nl: u64 = rt::bytes::find_byte(raw, cur, limit, b'\n');
spans.push((cur, nl));
if nl == limit {
break;
}
cur = nl + 1;
}
heapsort_line_spans(raw, &mut spans);
let mut hasher: ParityHasher = parity_hasher_new(algo);
let nl_byte: [u8; 1] = *b"\n";
for idx in 0..spans.len() as u64 {
let (s, e): (u64, u64) = spans[idx as usize];
if e > s && e <= n {
parity_hasher_update(&mut hasher, &raw[s as usize..e as usize]);
}
if idx + 1 < spans.len() as u64 || trailing_nl {
parity_hasher_update(&mut hasher, &nl_byte);
}
}
parity_hasher_finish(&mut hasher)
}

/// Computes the BLAKE3 digest of `raw` after sorting `\n`-delimited lines byte-lexicographically,
/// preserving exact trailing-newline presence so an already-sorted input hashes identically to
/// `std.hash.blake3(raw)`.
pub(crate) fn hash_sorted_lines(raw: &[u8]) -> [u8; 32] {
hash_sorted_lines_with(raw, ParityHash::Blake3)
}
