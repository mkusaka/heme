//! Slabs for blocks of 16, 32, and 64 bytes (`std/rt/slab.blood`, function by function).
//!
//! A slab has 16 KiB and one class. The thread that carves it owns it and takes its own frees back onto a
//! list in it. Frees by other threads are only counted. A slab whose blocks have all come back is kept for
//! the next use or goes back to the system. A thread that ends gives its slabs up: the free that brings the
//! last block back then releases them.
//!
//! Slabs come in chunks of 1 MiB. Whether an address belongs to one is a check of a range and a bit, so a
//! block of the system is never read to find out.
//!
//! Addresses are plain numbers here, as in Blood. The memory of a chunk is exposed when it is mapped.
use crate::small::cache::{Table, link, next_of};
use crate::small::raw::{
    add, cas, load, load_atomic, map_chunk, map_table, page_size, release_pages, store,
    store_atomic, trap, unmap_chunk,
};
use crate::small::{DOUBLE_FREE, SCRUB, USE_AFTER_FREE};
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering, fence};

pub const SLAB: usize = 16 * 1024;
pub const CHUNK: usize = 1 << 20;
const CHUNK_SHIFT: usize = 20;
/// At most this many chunks are mapped at once, below the number of mappings that Linux allows.
const CHUNKS: isize = 16384;
const CHUNK_SLABS: usize = 63;
/// The bitmap of chunks has two levels: 64 words of 4 TiB each, and a table of 512 KiB for each in use.
const L1_WORDS: usize = 64;
const L1_SHIFT: usize = 42;
const L2_BYTES: usize = 512 * 1024;
const ADDRESS_LIMIT: usize = 1 << 48;

/// A thread keeps a quarter of the slabs it owns when they are empty, but 4 MiB to 64 MiB.
pub const KEEP: usize = 256;
const KEEP_MAX: usize = 4096;
/// How many full slabs are looked at for an empty one before a new one is made.
const SCAN: usize = 8;

pub const CLASSES: usize = 3;
/// The class of blocks of 16 bytes. 0 has 32 bytes, and 1 has 64.
pub const BOX16: usize = 2;

/// The part before the first block.
pub const HEADER: usize = 384;
/// The table of the owner, or 0.
const OWNER: usize = 0;
/// Blocks that are out, as far as the owner knows.
const OUT: usize = 8;
const FREE: usize = 16;
/// Where the blocks begin that were never handed out.
const BUMP: usize = 24;
const PREV: usize = 32;
const NEXT: usize = 40;
const LIST: usize = 48;
/// The class plus one. 0 stands for a slab that is not in use.
const CLASS: usize = 56;
/// Frees by other threads, on a cache line of its own. In a slab without an owner it counts up to 0.
const REMOTE: usize = 64;
/// One bit for each block on the owner's list.
const BITS: usize = 128;
/// One bit for each block that another thread has freed.
const REMOTE_BITS: usize = 256;
const BIT_WORDS: usize = 16;

/// The lists of a thread for each class.
const CUR: usize = 0;
const AVAIL: usize = 1;
const FULL: usize = 2;

static LOW: AtomicUsize = AtomicUsize::new(0);
static HIGH: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicIsize = AtomicIsize::new(0);
static L1: [AtomicUsize; L1_WORDS] = [const { AtomicUsize::new(0) }; L1_WORDS];

/// The chunks that are mapped now.
#[cfg(test)]
pub fn live_chunks() -> isize {
    LIVE.load(Ordering::Acquire)
}

#[inline(always)]
const fn shift(k: usize) -> usize {
    if k == BOX16 { 4 } else { 5 + k }
}
#[inline(always)]
pub const fn block_bytes(k: usize) -> usize {
    1 << shift(k)
}
#[inline(always)]
pub const fn slab_of(addr: usize) -> usize {
    addr & !(SLAB - 1)
}

/// `slab_in_range`: the range holds blocks of the system as well.
#[inline(always)]
fn in_range(addr: usize) -> bool {
    let low = LOW.load(Ordering::Acquire);
    addr.wrapping_sub(low) < HIGH.load(Ordering::Acquire).wrapping_sub(low)
}
#[inline(always)]
fn l2(addr: usize) -> usize {
    L1[(addr >> L1_SHIFT) & (L1_WORDS - 1)].load(Ordering::Acquire)
}
#[inline(always)]
fn bit_at(addr: usize) -> (usize, usize) {
    let i = (addr >> CHUNK_SHIFT) & ((L2_BYTES << 3) - 1);
    ((i >> 6) << 3, 1 << (i & 63))
}
/// `slab_holds`: whether `addr` is in a chunk of slabs.
#[inline(always)]
pub fn holds(addr: usize) -> bool {
    if !in_range(addr) {
        return false;
    }
    let table = l2(addr);
    if table == 0 {
        return false;
    }
    let (at, bit) = bit_at(addr);
    // SAFETY: `table` is a bitmap of `L2_BYTES` that is never unmapped, and `at` is inside.
    unsafe { load_atomic(table + at) & bit != 0 }
}
/// `slab_l2_make`, `map_table_once`.
fn l2_make(addr: usize) -> usize {
    let cell = &L1[(addr >> L1_SHIFT) & (L1_WORDS - 1)];
    let have = cell.load(Ordering::Acquire);
    if have != 0 {
        return have;
    }
    map_table(cell, L2_BYTES)
}
/// `slab_range_widen`: the upper end goes first, so the range never looks negative to a reader.
fn widen(chunk: usize) {
    HIGH.fetch_max(chunk + CHUNK, Ordering::AcqRel);
    let mut low = LOW.load(Ordering::Acquire);
    while low == 0 || low > chunk {
        match LOW.compare_exchange(low, chunk, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => break,
            Err(now) => low = now,
        }
    }
}
/// `slab_chunk_mark`
fn chunk_mark(table: usize, chunk: usize, mapped: bool) {
    let (at, bit) = bit_at(chunk);
    // SAFETY: as in `holds`.
    unsafe {
        let mut old = load_atomic(table + at);
        while let Err(now) = cas(table + at, old, if mapped { old | bit } else { old & !bit }) {
            old = now;
        }
    }
}

/// `slab_index`
#[inline(always)]
const fn index(s: usize, addr: usize, k: usize) -> usize {
    (addr - s - HEADER) >> shift(k)
}
/// `slab_foreign`: whether `addr` is no block of the class `k` in the slab `s`.
///
/// # Safety
/// `s` is a slab in a mapped chunk.
#[inline(always)]
pub unsafe fn foreign(s: usize, addr: usize, k: usize) -> bool {
    let off = addr - s;
    // SAFETY: the caller promises that the header is mapped. The class is always accessed atomically.
    off < HEADER
        || (off - HEADER) & (block_bytes(k) - 1) != 0
        || unsafe { load_atomic(s + CLASS) } != k + 1
}
/// `slab_owned`
///
/// # Safety
/// As for [`foreign`].
#[inline(always)]
pub unsafe fn owned(s: usize, table: usize) -> bool {
    // SAFETY: as in `foreign`.
    table != 0 && unsafe { load_atomic(s + OWNER) } == table
}
/// `slab_cacheable_small`: whether the thread of `table` may keep the block on its own list. A block of the
/// system may be kept, and one of a slab only by its owner.
#[inline(always)]
pub fn cacheable(k: usize, addr: usize, table: usize) -> bool {
    if !holds(addr) {
        return true;
    }
    let s = slab_of(addr);
    // SAFETY: the chunk is mapped: a block that is being freed is out, which keeps its slab.
    unsafe { owned(s, table) && !foreign(s, addr, k) }
}
/// `slab_listed`: whether the block is on the list of its owner.
///
/// # Safety
/// As for [`foreign`].
unsafe fn listed(s: usize, addr: usize, k: usize) -> bool {
    if k >= CLASSES
        || addr < s + HEADER
        || addr - s >= SLAB
        || (addr - s - HEADER) & (block_bytes(k) - 1) != 0
    {
        return false;
    }
    let i = index(s, addr, k);
    // SAFETY: a slab has at most 1000 blocks, so the word is in the header.
    unsafe { load_atomic(s + BITS + ((i >> 6) << 3)) & (1 << (i & 63)) != 0 }
}
/// `slab_remote_freed`
///
/// # Safety
/// As for [`foreign`], and `addr` is a block of the slab.
unsafe fn remote_freed(s: usize, addr: usize, k: usize) -> bool {
    let i = index(s, addr, k);
    // SAFETY: as in `listed`.
    unsafe { load_atomic(s + REMOTE_BITS + ((i >> 6) << 3)) & (1 << (i & 63)) != 0 }
}
/// `slab_mark`: the owner alone writes these bits, so no compare-and-set is needed.
///
/// # Safety
/// As for [`remote_freed`], and this thread owns the slab.
#[inline(always)]
unsafe fn mark(s: usize, addr: usize, k: usize, on: bool) {
    let i = index(s, addr, k);
    let (off, bit) = ((i >> 6) << 3, 1 << (i & 63));
    // SAFETY: as in `listed`.
    unsafe {
        let word = load_atomic(s + BITS + off);
        if on && (word | load_atomic(s + REMOTE_BITS + off)) & bit != 0 {
            trap(DOUBLE_FREE);
        }
        store_atomic(s + BITS + off, if on { word | bit } else { word & !bit });
    }
}
/// `slab_mark_remote`: whether the block was free already.
///
/// # Safety
/// As for [`remote_freed`].
unsafe fn mark_remote(s: usize, addr: usize, k: usize) -> bool {
    let i = index(s, addr, k);
    let (at, bit) = (s + REMOTE_BITS + ((i >> 6) << 3), 1 << (i & 63));
    // SAFETY: as in `listed`.
    unsafe {
        let mut old = load_atomic(at);
        loop {
            match cas(at, old, old | bit) {
                Ok(_) => return old & bit != 0,
                Err(now) => old = now,
            }
        }
    }
}

/// `slab_chunk_new`: 0 when there is none.
fn chunk_new() -> usize {
    if LIVE.fetch_add(1, Ordering::AcqRel) < CHUNKS {
        let chunk = map_chunk();
        if chunk != 0 {
            let table = if chunk + CHUNK <= ADDRESS_LIMIT {
                l2_make(chunk)
            } else {
                0
            };
            if table != 0 {
                // SAFETY: the chunk was mapped just now, and nobody else knows it.
                unsafe { store_atomic(chunk, CHUNK_SLABS) };
                widen(chunk);
                chunk_mark(table, chunk, true);
                return chunk;
            }
            // SAFETY: as above, and it is not used again.
            unsafe { unmap_chunk(chunk) };
        }
    }
    LIVE.fetch_sub(1, Ordering::AcqRel);
    0
}
/// `slab_chunk_unmap`. With `scrub` the chunk stays, so that a late free is still found.
///
/// # Safety
/// No slab of the chunk is in use.
unsafe fn chunk_unmap(chunk: usize, scrub: bool) {
    if scrub {
        return;
    }
    chunk_mark(l2(chunk), chunk, false);
    // SAFETY: the caller promises that nobody uses it.
    unsafe { unmap_chunk(chunk) };
    LIVE.fetch_sub(1, Ordering::AcqRel);
}
/// `slab_chunk_drop`: `n` slabs of the chunk have gone back.
///
/// # Safety
/// They are not in use, and each is counted once.
unsafe fn chunk_drop(chunk: usize, n: usize) {
    // SAFETY: the chunk is mapped until its count is 0.
    unsafe {
        if add(chunk, n.wrapping_neg()) == n {
            chunk_unmap(chunk, SCRUB);
        }
    }
}
/// `slab_chunk_claim`
fn chunk_claim(t: &Table) -> bool {
    if t.spent.get() {
        return false;
    }
    let full = LIVE.load(Ordering::Acquire) >= CHUNKS;
    let chunk = if full { 0 } else { chunk_new() };
    if chunk == 0 {
        if !full {
            t.spent.set(true);
        }
        return false;
    }
    t.cursor.set(chunk + SLAB);
    t.limit.set(chunk + CHUNK);
    true
}
/// `slab_page`: a kept slab, or the next one of the thread's chunk. 0 when there is none.
fn page(t: &Table) -> usize {
    let kept = t.kept.get();
    if kept != 0 {
        // SAFETY: a kept slab belongs to this thread.
        t.kept.set(unsafe { load(kept + NEXT) });
        t.kept_n.set(t.kept_n.get() - 1);
        return kept;
    }
    let mine = t.cursor.get() != 0 && t.cursor.get() < t.limit.get();
    if !mine && !chunk_claim(t) {
        return 0;
    }
    let at = t.cursor.get();
    t.cursor.set(at + SLAB);
    t.owned.set(t.owned.get() + 1);
    at
}
/// `slab_can_madvise`
pub fn can_advise(addr: usize, page: usize) -> bool {
    addr != 0 && page.is_power_of_two() && page <= SLAB && addr & (page - 1) == 0
}
/// `slab_release`: gives an empty slab back to the system.
///
/// # Safety
/// No block of the slab is out, and no list has it.
#[cold]
unsafe fn release(s: usize) {
    let chunk = s & !(CHUNK - 1);
    // SAFETY: the caller promises that the slab is not in use. Its chunk is mapped until it is counted.
    unsafe {
        store_atomic(s + CLASS, 0);
        store_atomic(s + OWNER, 0);
        if !SCRUB && cas(chunk, 1, 0).is_ok() {
            chunk_unmap(chunk, SCRUB);
            return;
        }
        if can_advise(s, page_size()) {
            release_pages(s, SLAB);
        }
        chunk_drop(chunk, 1);
    }
}
fn owned_dec(t: &Table) {
    t.owned.set(t.owned.get().saturating_sub(1));
}
/// `slab_keep_limit`
pub fn keep_limit(owned: usize) -> usize {
    (owned >> 2).clamp(KEEP, KEEP_MAX)
}
/// `slab_retire`
///
/// # Safety
/// The slab is empty, belongs to the thread of `t`, and is on no list.
#[cold]
unsafe fn retire(t: &Table, s: usize, k: usize) {
    // SAFETY: the caller promises it.
    unsafe {
        if t.kept_n.get() < keep_limit(t.owned.get()) {
            store(s + NEXT, t.kept.get());
            t.kept.set(s);
            t.kept_n.set(t.kept_n.get() + 1);
        } else {
            check_listed(s, k);
            owned_dec(t);
            release(s);
        }
    }
}
/// `slab_clear`
///
/// # Safety
/// The slab is empty and belongs to this thread.
unsafe fn clear(s: usize) {
    // SAFETY: all of it is in the header.
    unsafe {
        store(s + OUT, 0);
        store(s + FREE, 0);
        store(s + BUMP, HEADER);
        store_atomic(s + REMOTE, 0);
        for w in 0..BIT_WORDS {
            store_atomic(s + BITS + (w << 3), 0);
            store_atomic(s + REMOTE_BITS + (w << 3), 0);
        }
    }
}
/// `slab_block_intact`: whether nobody has written to a block since it was freed.
///
/// # Safety
/// The slab belongs to this thread.
unsafe fn block_intact(s: usize, addr: usize, k: usize) -> bool {
    // SAFETY: `addr` is only read when it is a free block of the slab.
    unsafe {
        if !listed(s, addr, k) {
            return false;
        }
        let size = block_bytes(k);
        let next = next_of(addr);
        let good = next == 0
            || slab_of(next) == s
                && next != addr
                && next >= s + HEADER
                && (next - s - HEADER) & (size - 1) == 0;
        good && crate::small::raw::is_scrubbed(addr + 8, addr + size)
    }
}
/// `slab_check_listed`: with `SCRUB`, finds writes to free blocks before their list is forgotten.
///
/// # Safety
/// As for [`block_intact`].
#[cold]
unsafe fn check_listed(s: usize, k: usize) {
    if !SCRUB {
        return;
    }
    // SAFETY: the caller promises it.
    unsafe {
        let mut b = load(s + FREE);
        for _ in 0..SLAB >> 4 {
            if b == 0 {
                break;
            }
            if !block_intact(s, b, k) {
                trap(USE_AFTER_FREE);
            }
            b = next_of(b);
        }
    }
}
/// `slab_fresh`: an empty slab of the class `k`, or 0.
#[cold]
fn fresh(t: &Table, k: usize) -> usize {
    let s = page(t);
    if s != 0 {
        // SAFETY: `page` gives a slab that only this thread knows.
        unsafe {
            let class = load_atomic(s + CLASS);
            if class != 0 {
                check_listed(s, class - 1);
            }
            store_atomic(s + CLASS, k + 1);
            store(s + LIST, CUR);
            store(s + PREV, 0);
            store(s + NEXT, 0);
            clear(s);
            store_atomic(s + OWNER, t.id());
        }
    }
    s
}
/// `slab_empty`
///
/// # Safety
/// The slab belongs to this thread.
#[inline(always)]
unsafe fn empty(s: usize) -> bool {
    // SAFETY: as in `clear`.
    unsafe { load(s + OUT) == load_atomic(s + REMOTE) }
}
/// `ring_push`
///
/// # Safety
/// The slab belongs to the thread of `t` and is on no list.
unsafe fn ring_push(t: &Table, k: usize, list: usize, s: usize) {
    let cell = &t.slabs[k][list];
    let head = cell.get();
    // SAFETY: all slabs on a ring belong to its thread.
    unsafe {
        if head == 0 {
            store(s + PREV, s);
            store(s + NEXT, s);
        } else {
            let tail = load(head + PREV);
            store(s + PREV, tail);
            store(s + NEXT, head);
            store(tail + NEXT, s);
            store(head + PREV, s);
        }
        store(s + LIST, list);
    }
    cell.set(s);
}
/// `ring_unlink`
///
/// # Safety
/// The slab is on this ring.
unsafe fn ring_unlink(t: &Table, k: usize, list: usize, s: usize) {
    let cell = &t.slabs[k][list];
    // SAFETY: as in `ring_push`.
    unsafe {
        let next = load(s + NEXT);
        if next == s {
            cell.set(0);
        } else {
            let prev = load(s + PREV);
            store(prev + NEXT, next);
            store(next + PREV, prev);
            if cell.get() == s {
                cell.set(next);
            }
        }
        store(s + LIST, CUR);
    }
}
/// `slab_pop`: a block of the slab, or 0 when it is full.
///
/// # Safety
/// The slab belongs to this thread and has the class `k`.
#[inline(always)]
pub unsafe fn pop(s: usize, k: usize) -> usize {
    // SAFETY: free blocks and the header belong to this thread.
    unsafe {
        let free = load(s + FREE);
        if free != 0 {
            if SCRUB && !block_intact(s, free, k) {
                trap(USE_AFTER_FREE);
            }
            store(s + FREE, next_of(free));
            store(free, 0);
            mark(s, free, k, false);
            store(s + OUT, load(s + OUT) + 1);
            return free;
        }
        let at = load(s + BUMP);
        let step = block_bytes(k);
        if at + step > SLAB {
            return 0;
        }
        store(s + BUMP, at + step);
        store(s + OUT, load(s + OUT) + 1);
        s + at
    }
}
/// `slab_find_empty`: a full slab whose blocks have all come back from other threads, or 0.
fn find_empty(t: &Table, k: usize) -> usize {
    let cell = &t.slabs[k][FULL];
    let head = cell.get();
    if head == 0 {
        return 0;
    }
    let mut s = head;
    for _ in 0..SCAN {
        // SAFETY: as in `ring_push`.
        unsafe {
            if empty(s) {
                return s;
            }
            s = load(s + NEXT);
        }
        if s == head {
            return 0;
        }
    }
    cell.set(s);
    0
}
/// `slab_next`
#[cold]
fn next_slab(t: &Table, k: usize) -> usize {
    let avail = t.slabs[k][AVAIL].get();
    // SAFETY: the slabs are on the rings that they are taken from.
    unsafe {
        if avail != 0 {
            ring_unlink(t, k, AVAIL, avail);
            if empty(avail) {
                check_listed(avail, k);
                clear(avail);
            }
            return avail;
        }
        let s = find_empty(t, k);
        if s != 0 {
            ring_unlink(t, k, FULL, s);
            check_listed(s, k);
            clear(s);
            return s;
        }
    }
    fresh(t, k)
}
/// `slab_take`: a block of the class `k`, or 0 when there is no slab to be had.
#[inline]
pub fn take(t: &Table, k: usize) -> usize {
    let cur = t.slabs[k][CUR].get();
    if cur != 0 {
        // SAFETY: the current slab belongs to this thread.
        let got = unsafe { pop(cur, k) };
        if got != 0 {
            return got;
        }
    }
    refill(t, cur, k)
}
/// `slab_take_refill`
#[cold]
fn refill(t: &Table, cur: usize, k: usize) -> usize {
    if cur != 0 {
        // SAFETY: the current slab is on no ring.
        unsafe { ring_push(t, k, FULL, cur) };
    }
    let next = next_slab(t, k);
    t.slabs[k][CUR].set(next);
    if next == 0 {
        return 0;
    }
    // SAFETY: as in `take`.
    unsafe { pop(next, k) }
}
/// Up to `most` more blocks of the current slab, linked through their first words, and how many
/// (`box_alloc_16_refill`).
pub fn take_ahead(t: &Table, k: usize, most: usize) -> (usize, usize) {
    let cur = t.slabs[k][CUR].get();
    let (mut head, mut depth) = (0, 0);
    while cur != 0 && depth < most {
        // SAFETY: the current slab belongs to this thread, and so does a block that it hands out.
        unsafe {
            let got = pop(cur, k);
            if got == 0 {
                break;
            }
            store(got, head);
            head = got;
        }
        depth += 1;
    }
    (head, depth)
}
/// `slab_give`: takes back a block that no cache keeps.
///
/// # Safety
/// `holds(addr)`, and the caller gives the block away.
pub unsafe fn give(k: usize, addr: usize, table: Option<&Table>) {
    let s = slab_of(addr);
    // SAFETY: the block is out, so its slab is mapped until the count below. A block that is not out is
    // found by the bits of the header.
    unsafe {
        if foreign(s, addr, k) {
            trap(DOUBLE_FREE);
        }
        if let Some(t) = table
            && owned(s, t.id())
        {
            return give_own(t, s, k, addr);
        }
        if listed(s, addr, k) || mark_remote(s, addr, k) {
            trap(DOUBLE_FREE);
        }
        // Pairs with the fences of the owner: of two threads that free one block, one sees the other's bit.
        fence(Ordering::SeqCst);
        if listed(s, addr, k) {
            trap(DOUBLE_FREE);
        }
        if SCRUB {
            crate::small::raw::scrub(addr, addr + block_bytes(k));
        }
        if add(s + REMOTE, 1) == usize::MAX {
            release(s);
        }
    }
}
/// `slab_give_own`
///
/// # Safety
/// The slab belongs to the thread of `t`, and `addr` is a block of it.
unsafe fn give_own(t: &Table, s: usize, k: usize, addr: usize) {
    // SAFETY: the caller promises it.
    unsafe {
        let out = load(s + OUT);
        if out == 0 || addr - s >= load(s + BUMP) {
            trap(DOUBLE_FREE);
        }
        mark(s, addr, k, true);
        fence(Ordering::SeqCst);
        if remote_freed(s, addr, k) {
            trap(DOUBLE_FREE);
        }
        if SCRUB {
            crate::small::raw::scrub(addr + 8, addr + block_bytes(k));
        }
        store(addr, link(addr, load(s + FREE)));
        finish_run(t, s, k, addr, 1);
    }
}
/// `slab_finish_own_run`: `count` blocks that begin at `head` are on the list of the slab now.
///
/// # Safety
/// As for [`give_own`].
unsafe fn finish_run(t: &Table, s: usize, k: usize, head: usize, count: usize) {
    // SAFETY: the caller promises it.
    unsafe {
        let out = load(s + OUT);
        if out < count {
            trap(DOUBLE_FREE);
        }
        store(s + FREE, head);
        store(s + OUT, out - count);
        let list = load(s + LIST);
        if list != CUR {
            if empty(s) {
                ring_unlink(t, k, list, s);
                retire(t, s, k);
            } else if list == FULL {
                ring_unlink(t, k, FULL, s);
                ring_push(t, k, AVAIL, s);
            }
        }
    }
}
/// `cache_drain_batch_small`: takes back blocks that a cache has given up. One fence serves all of them.
///
/// # Safety
/// The caller gives the blocks away. They are of the class `k` or from the system.
#[cold]
pub unsafe fn give_batch(k: usize, t: Option<&Table>, blocks: &mut [usize]) {
    let mut own = 0;
    for i in 0..blocks.len() {
        let block = blocks[i];
        let s = slab_of(block);
        // SAFETY: the blocks are out for their slabs, which are mapped therefore.
        unsafe {
            if !holds(block) {
                crate::small::cache::free_host(k, block);
            } else if t.is_none_or(|t| !owned(s, t.id())) || foreign(s, block, k) {
                give(k, block, t);
            } else {
                if load(s + OUT) == 0 || block - s >= load(s + BUMP) {
                    trap(DOUBLE_FREE);
                }
                mark(s, block, k, true);
                blocks[own] = block;
                own += 1;
            }
        }
    }
    let Some(t) = t.filter(|_| own > 0) else {
        return;
    };
    fence(Ordering::SeqCst);
    let (mut slab, mut head, mut count) = (0, 0, 0);
    for &block in &blocks[..own] {
        let s = slab_of(block);
        // SAFETY: all of these blocks are in slabs of this thread. A slab is not retired before all of its
        // blocks are counted: `OUT` still has those that come later.
        unsafe {
            if remote_freed(s, block, k) {
                trap(DOUBLE_FREE);
            }
            if s != slab {
                if slab != 0 {
                    finish_run(t, slab, k, head, count);
                }
                (slab, head, count) = (s, load(s + FREE), 0);
            }
            store(block, link(block, head));
        }
        head = block;
        count += 1;
    }
    // SAFETY: as above.
    unsafe { finish_run(t, slab, k, head, count) };
}
/// `slab_abandon`: from now on every free of the slab counts, and the last one releases it.
///
/// # Safety
/// The slab belongs to this thread and is on no list.
unsafe fn abandon(s: usize) {
    // SAFETY: after the count another thread may release the slab, so it is not touched again.
    unsafe {
        let class = load_atomic(s + CLASS);
        check_listed(s, class - 1);
        let out = load(s + OUT);
        store_atomic(s + OWNER, 0);
        if add(s + REMOTE, out.wrapping_neg()) == out {
            release(s);
        } else {
            // Nobody owns the blocks that are still out, so no list may take them.
            crate::small::cache::share();
        }
    }
}
/// `slab_abandon_ring`
fn abandon_ring(t: &Table, k: usize, list: usize) {
    let head = t.slabs[k][list].replace(0);
    let mut s = head;
    while s != 0 {
        // SAFETY: the ring belongs to this thread. The next slab is read before this one may go away.
        let next = unsafe {
            let next = load(s + NEXT);
            abandon(s);
            next
        };
        owned_dec(t);
        s = if next == head { 0 } else { next };
    }
}
/// `slab_abandon_all`: for a thread that ends.
pub fn abandon_all(t: &Table) {
    for k in 0..CLASSES {
        let cur = t.slabs[k][CUR].replace(0);
        if cur != 0 {
            // SAFETY: as in `take`.
            unsafe { abandon(cur) };
        }
        abandon_ring(t, k, AVAIL);
        abandon_ring(t, k, FULL);
    }
    let mut s = t.kept.replace(0);
    while s != 0 {
        // SAFETY: kept slabs are empty and belong to this thread.
        unsafe {
            let next = load(s + NEXT);
            check_listed(s, load_atomic(s + CLASS) - 1);
            release(s);
            s = next;
        }
    }
    let (cursor, limit) = (t.cursor.replace(0), t.limit.replace(0));
    if cursor != 0 && cursor < limit {
        // SAFETY: the slabs from the cursor on were never used.
        unsafe { chunk_drop(cursor & !(CHUNK - 1), (limit - cursor) / SLAB) };
    }
    t.kept_n.set(0);
    t.spent.set(false);
    t.owned.set(0);
}
/// `slab_holds_listed`: whether the block is on the list of a slab of this thread already.
#[cold]
pub fn holds_listed(k: usize, addr: usize, table: usize) -> bool {
    if k >= CLASSES || !holds(addr) {
        return false;
    }
    let s = slab_of(addr);
    // SAFETY: with `SCRUB` no chunk is unmapped, and only slabs of this thread are looked into.
    unsafe {
        owned(s, table) && !foreign(s, addr, k) && (listed(s, addr, k) || remote_freed(s, addr, k))
    }
}

#[cfg(test)]
#[path = "slab_block_tests.rs"]
mod block_tests;
#[cfg(test)]
#[path = "slab_upstream_tests.rs"]
mod upstream_tests;
