//! BLAKE3 with the plain hash function only (no key, 32 bytes of output).
//!
//! A chunk is 1,024 bytes, compressed block by block, and the chunks are the leaves of a binary
//! tree whose parents compress the chaining values of their two children. Sixteen chunks are
//! compressed at a time, as two batches of eight lanes, and their parents are merged while they
//! are still spread over the lanes.
//!
//! [`hash`] takes a whole input and [`Hasher`] takes it in pieces. [`subtree_cv`] and the functions
//! next to it hash parts of an input in any order, also on several threads.
//!
//! ```
//! let mut h = heme_blake3::Hasher::new();
//! h.update(b"a");
//! h.update(b"b");
//! assert_eq!(h.finish(), heme_blake3::hash(b"ab"));
//! ```
mod lanes;

use lanes::{Four, Lanes, Pair, Row};

/// The bytes of a leaf of the tree.
pub const CHUNK: usize = 1024;
const BLOCK: usize = 64;
/// Blocks of a chunk.
const BLOCKS: usize = CHUNK / BLOCK;
/// Batches of sixteen chunks in one stack of groups: 4 MiB.
const MAX_BATCHES: usize = 256;

const START: u32 = 1;
const END: u32 = 2;
const PARENT: u32 = 4;
const ROOT: u32 = 8;

const IV: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

/// A chaining value: the result of a subtree that is not the whole input.
pub type Cv = [u32; 8];
/// Chaining values of `N` subtrees side by side: word `w` of subtree `k` is `[w][k]`.
type Group<const N: usize> = [[u32; N]; 8];

/// A quarter round on whole vectors. The message goes in before `b`, which is the last to be
/// ready.
#[inline(always)]
fn quarter<V: Lanes>(v: &mut [V; 16], [a, b, c, d]: [usize; 4], x: V, y: V) {
    v[a] = v[a].add(x).add(v[b]);
    v[d] = v[d].xor(v[a]).rot16();
    v[c] = v[c].add(v[d]);
    v[b] = v[b].xor(v[c]).rot12();
    v[a] = v[a].add(y).add(v[b]);
    v[d] = v[d].xor(v[a]).rot8();
    v[c] = v[c].add(v[d]);
    v[b] = v[b].xor(v[c]).rot7();
}

/// Calls a macro with the message words of each of the seven rounds.
macro_rules! rounds {
    ($round:ident) => {
        $round!(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        $round!(2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8);
        $round!(3, 4, 10, 12, 13, 2, 7, 14, 6, 5, 9, 0, 11, 15, 8, 1);
        $round!(10, 7, 12, 9, 14, 3, 13, 15, 4, 0, 11, 2, 5, 8, 1, 6);
        $round!(12, 13, 9, 11, 15, 10, 14, 8, 7, 2, 5, 3, 0, 1, 6, 4);
        $round!(9, 14, 11, 5, 8, 12, 15, 1, 13, 3, 0, 10, 2, 6, 4, 7);
        $round!(11, 15, 5, 0, 1, 9, 8, 6, 14, 10, 2, 12, 3, 4, 7, 13);
    };
}

/// `[f(0), f(1), ..]` for vectors. `std::array::from_fn` would compile `f` without the instructions that the caller made sure of.
macro_rules! each {
    ([$($n:literal)*] $i:ident => $e:expr) => {
        [$({
            let $i: usize = $n;
            $e
        }),*]
    };
}

/// Compresses one full block in every lane.
#[inline(always)]
fn mix<V: Lanes>(cv: &[V; 8], m: &[V; 16], low: V, high: V, flags: u32) -> [V; 8] {
    let iv = |i: usize| V::splat(IV[i]);
    let mut v = [
        cv[0],
        cv[1],
        cv[2],
        cv[3],
        cv[4],
        cv[5],
        cv[6],
        cv[7],
        iv(0),
        iv(1),
        iv(2),
        iv(3),
        low,
        high,
        V::splat(BLOCK as u32),
        V::splat(flags),
    ];
    macro_rules! round {
        ($a:literal, $b:literal, $c:literal, $d:literal, $e:literal, $f:literal, $g:literal,
         $h:literal, $i:literal, $j:literal, $k:literal, $l:literal, $m:literal, $n:literal,
         $o:literal, $p:literal) => {
            quarter(&mut v, [0, 4, 8, 12], m[$a], m[$b]);
            quarter(&mut v, [1, 5, 9, 13], m[$c], m[$d]);
            quarter(&mut v, [2, 6, 10, 14], m[$e], m[$f]);
            quarter(&mut v, [3, 7, 11, 15], m[$g], m[$h]);
            quarter(&mut v, [0, 5, 10, 15], m[$i], m[$j]);
            quarter(&mut v, [1, 6, 11, 12], m[$k], m[$l]);
            quarter(&mut v, [2, 7, 8, 13], m[$m], m[$n]);
            quarter(&mut v, [3, 4, 9, 14], m[$o], m[$p]);
        };
    }
    rounds!(round);
    each!([0 1 2 3 4 5 6 7] i => v[i].xor(v[i + 8]))
}

fn block_flags(block: usize) -> u32 {
    match block {
        0 => START,
        b if b == BLOCKS - 1 => END,
        _ => 0,
    }
}

/// The first `blocks` blocks of `N` chunks in a row.
#[inline(always)]
fn chunks<V: Lanes, const N: usize>(d: &[u8], counter: u64, blocks: usize) -> Group<N> {
    let d = &d[..N * CHUNK];
    let counters: [u64; N] = std::array::from_fn(|k| counter + k as u64);
    let low = V::load(&counters.map(|c| c as u32));
    let high = V::load(&counters.map(|c| (c >> 32) as u32));
    let mut cv = each!([0 1 2 3 4 5 6 7] i => V::splat(IV[i]));
    for b in 0..blocks {
        let m = V::blocks(d, b * BLOCK);
        cv = mix(&cv, &m, low, high, block_flags(b));
    }
    spread(cv)
}

#[inline(always)]
fn spread<V: Lanes, const N: usize>(cv: [V; 8]) -> Group<N> {
    let mut out = [[0; N]; 8];
    for (o, v) in out.iter_mut().zip(cv) {
        v.store(o);
    }
    out
}

/// The `N` parents of `2 * N` neighbors: even lanes are left children, odd ones right children.
#[inline(always)]
fn parents<V: Lanes, const N: usize, const M: usize>(g: &Group<M>) -> Group<N> {
    let m = each!([0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] i => {
        let words: [u32; N] = std::array::from_fn(|k| g[i % 8][2 * k + i / 8]);
        V::load(&words)
    });
    let zero = V::splat(0);
    let iv = each!([0 1 2 3 4 5 6 7] i => V::splat(IV[i]));
    spread(mix(&iv, &m, zero, zero, PARENT))
}

/// Eight lanes on the baseline of the target.
type Eight = Pair<Four>;

#[cfg(target_arch = "x86_64")]
mod avx2 {
    use super::{Group, lanes::Avx2};

    /// # Safety
    /// The processor must have AVX2.
    #[target_feature(enable = "avx2")]
    pub unsafe fn chunks(d: &[u8], counter: u64, blocks: usize) -> Group<8> {
        super::chunks::<Avx2, 8>(d, counter, blocks)
    }
    /// # Safety
    /// The processor must have AVX2.
    #[target_feature(enable = "avx2")]
    pub unsafe fn parents(g: &Group<16>) -> Group<8> {
        super::parents::<Avx2, 8, 16>(g)
    }
}

#[inline(never)]
fn chunks8(d: &[u8], counter: u64, blocks: usize) -> Group<8> {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        // SAFETY: just checked.
        return unsafe { avx2::chunks(d, counter, blocks) };
    }
    chunks::<Eight, 8>(d, counter, blocks)
}

#[inline(never)]
fn parents8(g: &Group<16>) -> Group<8> {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        // SAFETY: just checked.
        return unsafe { avx2::parents(g) };
    }
    parents::<Eight, 8, 16>(g)
}

#[inline(never)]
fn chunks4(d: &[u8], counter: u64, blocks: usize) -> Group<4> {
    chunks::<Four, 4>(d, counter, blocks)
}

fn join(a: Group<8>, b: Group<8>) -> Group<16> {
    std::array::from_fn(|w| std::array::from_fn(|k| if k < 8 { a[w][k] } else { b[w][k - 8] }))
}

fn chunks16(d: &[u8], counter: u64) -> Group<16> {
    join(
        chunks8(d, counter, BLOCKS),
        chunks8(&d[8 * CHUNK..], counter + 8, BLOCKS),
    )
}

fn lane<const N: usize>(g: &Group<N>, k: usize) -> Cv {
    std::array::from_fn(|w| g[w][k])
}

/// Compresses one block. The state is four rows of four words.
fn compress(cv: &Cv, block: &[u8; BLOCK], counter: u64, len: u32, flags: u32) -> Cv {
    let (words, _) = block.as_chunks::<4>();
    let m: [u32; 16] = std::array::from_fn(|i| u32::from_le_bytes(words[i]));
    let mut a = Four::load(cv);
    let mut b = Four::load(&cv[4..]);
    let mut c = Four::load(&IV);
    let mut d = Four::load(&[counter as u32, (counter >> 32) as u32, len, flags]);
    let mut half = |x: [u32; 4], y: [u32; 4], columns: bool| {
        let mut v = [a, b, c, d];
        v[0] = v[0].add(Four::load(&x)).add(v[1]);
        v[3] = v[3].xor(v[0]).rot16();
        v[2] = v[2].add(v[3]);
        v[1] = v[1].xor(v[2]).rot12();
        v[0] = v[0].add(Four::load(&y)).add(v[1]);
        v[3] = v[3].xor(v[0]).rot8();
        v[2] = v[2].add(v[3]);
        v[1] = v[1].xor(v[2]).rot7();
        // Turns the diagonals into columns, or back.
        [a, b, c, d] = if columns {
            [v[0], v[1].turn1(), v[2].turn2(), v[3].turn3()]
        } else {
            [v[0], v[1].turn3(), v[2].turn2(), v[3].turn1()]
        };
    };
    macro_rules! round {
        ($a:literal, $b:literal, $c:literal, $d:literal, $e:literal, $f:literal, $g:literal,
         $h:literal, $i:literal, $j:literal, $k:literal, $l:literal, $m:literal, $n:literal,
         $o:literal, $p:literal) => {
            half(
                [m[$a], m[$c], m[$e], m[$g]],
                [m[$b], m[$d], m[$f], m[$h]],
                true,
            );
            half(
                [m[$i], m[$k], m[$m], m[$o]],
                [m[$j], m[$l], m[$n], m[$p]],
                false,
            );
        };
    }
    rounds!(round);
    let mut out = [0; 8];
    a.xor(c).store(&mut out);
    b.xor(d).store(&mut out[4..]);
    out
}

fn bytes(cv: &Cv) -> [u8; 32] {
    let mut out = [0; 32];
    for (o, w) in out.as_chunks_mut::<4>().0.iter_mut().zip(cv) {
        *o = w.to_le_bytes();
    }
    out
}

fn parent(left: &Cv, right: &Cv, flags: u32) -> Cv {
    let mut block = [0; BLOCK];
    block[..32].copy_from_slice(&bytes(left));
    block[32..].copy_from_slice(&bytes(right));
    compress(&IV, &block, 0, BLOCK as u32, PARENT | flags)
}

/// The chaining value of the parent of two subtrees.
pub fn parent_cv(left: &Cv, right: &Cv) -> Cv {
    parent(left, right, 0)
}

/// The hash of an input whose tree has these two halves.
pub fn parent_root(left: &Cv, right: &Cv) -> [u8; 32] {
    bytes(&parent(left, right, ROOT))
}

fn chunk(d: &[u8], counter: u64, last: u32) -> Cv {
    let mut cv = IV;
    let end = d.len().saturating_sub(1) / BLOCK;
    for b in 0..=end {
        let part = &d[b * BLOCK..d.len().min((b + 1) * BLOCK)];
        let mut block = [0; BLOCK];
        let block = match part.try_into() {
            Ok(whole) => whole,
            Err(_) => {
                block[..part.len()].copy_from_slice(part);
                &block
            }
        };
        let flags = if b == 0 { START } else { 0 } | if b == end { END | last } else { 0 };
        cv = compress(&cv, block, counter, part.len() as u32, flags);
    }
    cv
}

/// The chaining value of a chunk that is not the whole input. `counter` is its number.
pub fn chunk_cv(d: &[u8], counter: u64) -> Cv {
    chunk(d, counter, 0)
}

/// The two halves of the tree above some neighbors.
fn halves4(g: &Group<4>) -> [Cv; 2] {
    [
        parent_cv(&lane(g, 0), &lane(g, 1)),
        parent_cv(&lane(g, 2), &lane(g, 3)),
    ]
}

fn halves8(g: &Group<8>) -> [Cv; 2] {
    halves4(&parents::<Four, 4, 8>(g))
}

fn halves16(g: &Group<16>) -> [Cv; 2] {
    halves8(&parents8(g))
}

fn top([left, right]: [Cv; 2]) -> Cv {
    parent_cv(&left, &right)
}

/// Subtrees of sixteen neighbors each, whose sizes are the bits of the number of batches.
struct Groups {
    levels: [Group<16>; 9],
    depth: usize,
    batches: usize,
}

impl Groups {
    fn new() -> Groups {
        Groups {
            levels: [[[0; 16]; 8]; 9],
            depth: 0,
            batches: 0,
        }
    }

    /// Adds sixteen chunks and merges every two groups of the same size.
    fn push(&mut self, d: &[u8], counter: u64) {
        self.levels[self.depth] = chunks16(d, counter);
        self.depth += 1;
        self.batches += 1;
        for _ in 0..self.batches.trailing_zeros() {
            self.depth -= 1;
            let (left, right) = (&self.levels[self.depth - 1], &self.levels[self.depth]);
            self.levels[self.depth - 1] = join(parents8(left), parents8(right));
        }
    }

    /// The halves of the whole tree. There is at least one group.
    fn halves(&self) -> [Cv; 2] {
        let mut h = halves16(&self.levels[self.depth - 1]);
        for g in self.levels[..self.depth - 1].iter().rev() {
            h = [top(halves16(g)), top(h)];
        }
        h
    }
}

/// The chaining value of a complete subtree: a power of two of whole chunks. `counter` is the
/// number of the first one.
pub fn subtree_cv(d: &[u8], counter: u64) -> Cv {
    match d.len() / CHUNK {
        1 => chunk_cv(d, counter),
        2 => {
            let (left, right) = d.split_at(CHUNK);
            parent_cv(&chunk_cv(left, counter), &chunk_cv(right, counter + 1))
        }
        4 => top(halves4(&chunks4(d, counter, BLOCKS))),
        8 => top(halves8(&chunks8(d, counter, BLOCKS))),
        n if n <= 16 * MAX_BATCHES => {
            let mut g = Groups::new();
            for (i, batch) in d.chunks(16 * CHUNK).enumerate() {
                g.push(batch, counter + 16 * i as u64);
            }
            top(g.halves())
        }
        n => {
            let (left, right) = d.split_at(d.len() / 2);
            let half = counter + n as u64 / 2;
            parent_cv(&subtree_cv(left, counter), &subtree_cv(right, half))
        }
    }
}

/// A hash in progress.
pub struct Hasher {
    /// The current chunk after `blocks` blocks.
    cv: Cv,
    blocks: usize,
    /// The next block. A full one waits until more input follows, since the last block of all is
    /// different.
    block: [u8; BLOCK],
    len: usize,
    /// Whole chunks before the current one, and their complete subtrees from left to right.
    chunks: u64,
    stack: [Cv; 54],
    depth: usize,
}

impl Default for Hasher {
    fn default() -> Hasher {
        Hasher::new()
    }
}

impl Hasher {
    pub fn new() -> Hasher {
        Hasher {
            cv: IV,
            blocks: 0,
            block: [0; BLOCK],
            len: 0,
            chunks: 0,
            stack: [[0; 8]; 54],
            depth: 0,
        }
    }

    /// Adds a complete subtree of `1 << shift` chunks, to which the number of chunks is aligned.
    fn push(&mut self, mut cv: Cv, shift: u32) {
        self.chunks += 1 << shift;
        for _ in 0..(self.chunks >> shift).trailing_zeros() {
            self.depth -= 1;
            cv = parent_cv(&self.stack[self.depth], &cv);
        }
        self.stack[self.depth] = cv;
        self.depth += 1;
    }

    /// Moves groups that started at the current chunk here. `max` batches fill an aligned subtree.
    fn take(&mut self, g: &Groups, max: usize) {
        if g.batches == max {
            self.push(top(g.halves()), 4 + max.trailing_zeros());
            return;
        }
        for g in &g.levels[..g.depth] {
            self.stack[self.depth] = top(halves16(g));
            self.depth += 1;
        }
        self.chunks += 16 * g.batches as u64;
    }

    fn absorb(&mut self, block: &[u8; BLOCK]) {
        let flags = block_flags(self.blocks);
        self.cv = compress(&self.cv, block, self.chunks, BLOCK as u32, flags);
        self.blocks += 1;
        if self.blocks == BLOCKS {
            let cv = std::mem::replace(&mut self.cv, IV);
            self.blocks = 0;
            self.push(cv, 0);
        }
    }

    /// Compresses the waiting block, after which more input follows.
    fn flush(&mut self) {
        if self.len == BLOCK {
            let block = self.block;
            self.len = 0;
            self.absorb(&block);
        }
    }

    fn wait(&mut self, d: &[u8]) {
        self.block[self.len..self.len + d.len()].copy_from_slice(d);
        self.len += d.len();
    }

    /// Whole blocks for as long as more input follows and `go` agrees.
    fn whole_blocks<'a>(&mut self, mut d: &'a [u8], go: impl Fn(&Hasher) -> bool) -> &'a [u8] {
        while d.len() > BLOCK
            && go(self)
            && let Some((block, rest)) = d.split_first_chunk()
        {
            self.absorb(block);
            d = rest;
        }
        d
    }

    /// Four or eight chunks that end the input for now: the last block of the last one waits.
    fn last_chunks<const N: usize>(&mut self, d: &[u8], g: &Group<N>) {
        for k in 0..N {
            let end = (k + 1) * CHUNK;
            let block = d[end - BLOCK..end].try_into().expect("a slice of 64");
            self.cv = lane(g, k);
            self.blocks = BLOCKS - 1;
            if k + 1 < N {
                self.absorb(block);
            } else {
                self.wait(block);
            }
        }
    }

    pub fn update(&mut self, mut d: &[u8]) {
        if d.len() <= BLOCK - self.len {
            return self.wait(d);
        }
        if self.len > 0 || self.blocks > 0 {
            self.flush();
            if self.len > 0 {
                let (now, rest) = d.split_at(d.len().min(BLOCK - self.len));
                self.wait(now);
                if rest.is_empty() {
                    return;
                }
                self.flush();
                d = rest;
            }
            d = self.whole_blocks(d, |h| h.blocks > 0);
        }
        // At least one byte stays for the last block.
        while d.len() > 16 * CHUNK {
            if self.chunks.is_multiple_of(16) {
                let shift = (self.chunks >> 4).trailing_zeros();
                let max = 1 << shift.min(MAX_BATCHES.trailing_zeros());
                let mut g = Groups::new();
                while g.batches < max && d.len() > 16 * CHUNK {
                    let (now, rest) = d.split_at(16 * CHUNK);
                    g.push(now, self.chunks + 16 * g.batches as u64);
                    d = rest;
                }
                self.take(&g, max);
            } else if self.chunks.is_multiple_of(8) {
                self.push(top(halves8(&chunks8(d, self.chunks, BLOCKS))), 3);
                d = &d[8 * CHUNK..];
            } else {
                let g = chunks16(d, self.chunks);
                for k in 0..16 {
                    self.push(lane(&g, k), 0);
                }
                d = &d[16 * CHUNK..];
            }
        }
        if d.len() > 8 * CHUNK {
            let g = chunks8(d, self.chunks, BLOCKS);
            if self.chunks.is_multiple_of(8) {
                self.push(top(halves8(&g)), 3);
            } else {
                for k in 0..8 {
                    self.push(lane(&g, k), 0);
                }
            }
            d = &d[8 * CHUNK..];
        }
        if d.len() == 8 * CHUNK {
            let g = chunks8(d, self.chunks, BLOCKS - 1);
            return self.last_chunks(d, &g);
        }
        if d.len() == 4 * CHUNK {
            let g = chunks4(d, self.chunks, BLOCKS - 1);
            return self.last_chunks(d, &g);
        }
        if d.len() > 4 * CHUNK {
            let g = chunks4(d, self.chunks, BLOCKS);
            for k in 0..4 {
                self.push(lane(&g, k), 0);
            }
            d = &d[4 * CHUNK..];
        }
        while d.len() > CHUNK {
            let (now, rest) = d.split_at(CHUNK);
            self.push(chunk_cv(now, self.chunks), 0);
            d = rest;
        }
        d = self.whole_blocks(d, |_| true);
        if !d.is_empty() {
            self.flush();
            self.wait(d);
        }
    }

    /// The hash of everything so far.
    pub fn finish(&self) -> [u8; 32] {
        let mut block = self.block;
        block[self.len..].fill(0);
        let start = if self.blocks == 0 { START } else { 0 };
        let root = |depth: usize| if depth == 0 { ROOT } else { 0 };
        let flags = start | END | root(self.depth);
        let mut cv = compress(&self.cv, &block, self.chunks, self.len as u32, flags);
        for (depth, left) in self.stack[..self.depth].iter().enumerate().rev() {
            cv = parent(left, &cv, root(depth));
        }
        bytes(&cv)
    }
}

/// The hash of an input in memory. Whole batches need no [`Hasher`].
pub fn hash(d: &[u8]) -> [u8; 32] {
    let root = |[left, right]: [Cv; 2]| parent_root(&left, &right);
    let n = d.len();
    if n <= CHUNK {
        return bytes(&chunk(d, 0, ROOT));
    }
    if n <= 2 * CHUNK {
        let (left, right) = d.split_at(CHUNK);
        return parent_root(&chunk_cv(left, 0), &chunk_cv(right, 1));
    }
    if n == 4 * CHUNK {
        return root(halves4(&chunks4(d, 0, BLOCKS)));
    }
    if n == 8 * CHUNK {
        return root(halves8(&chunks8(d, 0, BLOCKS)));
    }
    if n.is_multiple_of(16 * CHUNK) && n <= MAX_BATCHES * 16 * CHUNK {
        let mut g = Groups::new();
        for (i, batch) in d.chunks(16 * CHUNK).enumerate() {
            g.push(batch, 16 * i as u64);
        }
        return root(g.halves());
    }
    let mut h = Hasher::new();
    h.update(d);
    h.finish()
}

#[cfg(test)]
mod tests;
