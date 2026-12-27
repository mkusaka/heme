//! Free blocks that a thread keeps for itself (`std/rt/buf.blood`): a list for each class of block sizes up
//! to 4104 bytes. The classes of 16, 32, and 64 bytes get new blocks from [`slab`], the others from the
//! system.
use crate::small::raw::{is_scrubbed, load, scrub, store, trap};
use crate::small::slab::{self, BOX16, CLASSES, holds};
use crate::small::{DOUBLE_FREE, SCRUB, USE_AFTER_FREE};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ptr::with_exposed_provenance_mut;
#[cfg(not(target_vendor = "apple"))]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicBool, Ordering};

/// The largest block that is kept.
pub const MAX: usize = 4104;
const KINDS: usize = 15;
/// `BUF_ALLOC_SIZE_LUT`
pub const SIZES: [usize; KINDS] = [
    32, 64, 72, 104, 136, 200, 264, 392, 520, 776, 1032, 1544, 2056, 3080, 4104,
];
/// `buf_cache_depth`: at most 202 KiB for each thread.
pub const DEPTH: [usize; KINDS] = [256, 256, 128, 64, 128, 32, 64, 16, 32, 16, 16, 8, 8, 4, 8];
/// `CACHE_DRAIN_SMALL`: how many blocks go back from a full list of a slab class.
const DRAIN: usize = 128;
/// `BOX_CACHE_DEPTH`, `BOX_CACHE_DRAIN`, `BOX_STASH_CAP`
const DEPTH16: usize = 4096;
const DRAIN16: usize = 2048;
/// How many blocks a refill takes beside the one that is asked for.
const AHEAD16: usize = 255;
/// How many blocks go back at a time from a list of 16 bytes.
const BATCH16: usize = 512;
const STASH: usize = 256;

/// `%BufCacheExt`: what a thread has beside its shortest lists. Its address names the owner of a slab.
#[repr(align(16))]
pub struct Table {
    heads: [Cell<usize>; KINDS],
    /// For each class the current slab, those with free blocks, and the full ones.
    pub slabs: [[Cell<usize>; 3]; CLASSES],
    pub cursor: Cell<usize>,
    pub limit: Cell<usize>,
    pub kept: Cell<usize>,
    pub kept_n: Cell<usize>,
    pub owned: Cell<usize>,
    /// The system has refused a chunk, so none is asked for again.
    pub spent: Cell<bool>,
    stash: Cell<usize>,
    stash_n: Cell<usize>,
}
impl Table {
    pub const fn new() -> Table {
        Table {
            heads: [const { Cell::new(0) }; KINDS],
            slabs: [const { [const { Cell::new(0) }; 3] }; CLASSES],
            cursor: Cell::new(0),
            limit: Cell::new(0),
            kept: Cell::new(0),
            kept_n: Cell::new(0),
            owned: Cell::new(0),
            spent: Cell::new(false),
            stash: Cell::new(0),
            stash_n: Cell::new(0),
        }
    }
    #[cfg(test)]
    pub fn forget(&self, k: usize) {
        self.heads[k].set(0);
    }
    #[inline(always)]
    pub fn id(&self) -> usize {
        std::ptr::from_ref(self).addr()
    }
}
struct Local {
    head32: Cell<usize>,
    head64: Cell<usize>,
    head16: Cell<usize>,
    depth16: Cell<usize>,
    table: Cell<usize>,
    /// Whether `at_exit` will run for this thread.
    attached: Cell<bool>,
}
thread_local! {
    // Without a `Drop` it needs no registration, and it can be used until the thread is gone.
    static LOCAL: Local = const {
        Local {
            head32: Cell::new(0),
            head64: Cell::new(0),
            head16: Cell::new(0),
            depth16: Cell::new(0),
            table: Cell::new(0),
            attached: Cell::new(false),
        }
    };
}

/// `cache_encode_link`: a link in a free block. A write to freed memory seldom looks like one.
#[inline(always)]
pub const fn link(slot: usize, next: usize) -> usize {
    next ^ (slot >> 12)
}
/// # Safety
/// `slot` is a free block of this thread.
#[inline(always)]
pub unsafe fn next_of(slot: usize) -> usize {
    // SAFETY: the caller promises it.
    link(slot, unsafe { load(slot) })
}
/// The second word of a free block: how many blocks the list has from here on. With `SCRUB` the rest of it
/// checks the link.
const DEPTH_MASK: usize = 511;
/// # Safety
/// As for [`next_of`].
#[inline(always)]
unsafe fn depth_of(slot: usize) -> usize {
    // SAFETY: the caller promises it.
    unsafe { load(slot + 8) & DEPTH_MASK }
}
const fn tag(raw: usize) -> usize {
    (raw ^ (raw >> 55)) << 9
}

/// `class_of` for blocks of 17 to `MAX` bytes.
#[inline(always)]
pub const fn class_of(bytes: usize) -> usize {
    if bytes <= 32 {
        0
    } else if bytes <= 64 {
        1
    } else {
        // `class_of_ext`
        let x = bytes - 9;
        let top = usize::BITS as usize - 1 - x.leading_zeros() as usize;
        ((top << 1) + ((x >> (top - 1)) & 1)) - 9
    }
}
/// Whether a block of this layout is kept here. It is also what tells where to free it.
#[inline(always)]
pub const fn is_small(layout: Layout) -> bool {
    layout.size() <= MAX && layout.align() <= 16
}
const fn host_layout(k: usize) -> Layout {
    let size = if k == HOST16 { 16 } else { SIZES[k] };
    match Layout::from_size_align(size, 16) {
        Ok(layout) => layout,
        Err(_) => unreachable!(),
    }
}
/// Stands for blocks of 16 bytes where a class of `SIZES` is meant.
const HOST16: usize = KINDS;
/// The index of `SIZES` for a class of slabs.
const fn kind(k: usize) -> usize {
    if k == BOX16 { HOST16 } else { k }
}
pub fn host(kind: usize) -> usize {
    // SAFETY: the size is not 0.
    unsafe { System.alloc(host_layout(kind)) }.expose_provenance()
}
/// A block of a slab class that the system made, because there was no slab.
///
/// # Safety
/// The caller gives the block away.
pub unsafe fn free_host(k: usize, addr: usize) {
    // SAFETY: every block of the class has this layout.
    unsafe { System.dealloc(with_exposed_provenance_mut(addr), host_layout(kind(k))) }
}

/// `SAN_LATCH_MT`: a second thread has kept a block, or a thread gave up a slab with blocks that are still
/// out. Until then no block belongs to another thread, and a
/// free does not ask for its owner. It is right to ask or not to ask: a list may have blocks of others, and
/// they are told apart when they leave it. But a block that goes back to its owner at once is of more use.
static SHARED: AtomicBool = AtomicBool::new(false);
/// Notes the threads for `SHARED`.
fn count_thread() {
    static FIRST: AtomicBool = AtomicBool::new(false);
    if FIRST.swap(true, Ordering::Relaxed) {
        share();
    }
}
/// `rt_latch_slow_free`: from now on frees ask for the owner.
pub fn share() {
    SHARED.store(true, Ordering::Relaxed);
}
/// Called before a block without a class goes to the system. One of a slab would be freed with the wrong size.
#[inline(always)]
pub fn check_host(p: *mut u8) {
    if holds(p.addr()) {
        trap(DOUBLE_FREE);
    }
}
#[inline(always)]
fn asks_for_owner() -> bool {
    SCRUB || SHARED.load(Ordering::Relaxed)
}
/// Has `at_exit` called when this thread ends.
///
/// `thread_local` destructors do not serve: registering one may allocate. On macOS the storage of
/// `thread_local` goes away with the keys of the thread, so a key would find empty lists there. What the
/// system calls before that is registered without help from this allocator.
#[cfg(target_vendor = "apple")]
#[cold]
fn attach(l: &Local) {
    unsafe extern "C" {
        fn _tlv_atexit(f: unsafe extern "C" fn(*mut libc::c_void), arg: *mut libc::c_void);
    }
    l.attached.set(true);
    count_thread();
    // SAFETY: `at_exit` takes any argument. The function is what the standard library uses as well.
    unsafe { _tlv_atexit(at_exit, std::ptr::null_mut()) };
}
/// As above. Elsewhere the storage of `thread_local` stays until the thread is gone. Without a key the
/// memory of the thread stays until the program ends.
#[cfg(not(target_vendor = "apple"))]
#[cold]
fn attach(l: &Local) {
    static KEY: AtomicUsize = AtomicUsize::new(0);
    l.attached.set(true);
    count_thread();
    let mut key = KEY.load(Ordering::Acquire);
    if key == 0 {
        let mut new = 0;
        // SAFETY: `at_exit` is a function for this purpose.
        if unsafe { libc::pthread_key_create(&mut new, Some(at_exit)) } != 0 {
            return;
        }
        // The key 0 is a valid one.
        match KEY.compare_exchange(0, new as usize + 1, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => key = new as usize + 1,
            Err(old) => {
                // SAFETY: nobody else knows this key.
                unsafe { libc::pthread_key_delete(new) };
                key = old;
            }
        }
    }
    // SAFETY: the key is valid. The value only has to differ from null.
    unsafe {
        libc::pthread_setspecific(
            (key - 1) as libc::pthread_key_t,
            std::ptr::without_provenance(1),
        )
    };
}
/// Other destructors may allocate after this one. That attaches the thread again, and the system then calls
/// it once more.
unsafe extern "C" fn at_exit(_: *mut libc::c_void) {
    // The main thread ends with the program, which gives everything back at once. Miri does not know the call.
    #[cfg(all(target_vendor = "apple", not(miri)))]
    // SAFETY: the call has no side effects.
    if unsafe { libc::pthread_main_np() } != 0 {
        return;
    }
    LOCAL.with(|l| {
        l.attached.set(false);
        flush_local(l);
    });
}
/// `cache_ext`
#[inline(always)]
fn table(l: &Local) -> &Table {
    match l.table.get() {
        0 => new_table(l),
        // SAFETY: the table belongs to this thread, and only `flush_local` frees it.
        t => unsafe { &*with_exposed_provenance_mut::<Table>(t) },
    }
}
#[inline(always)]
fn table_if_any(l: &Local) -> Option<&Table> {
    // SAFETY: as in `table`.
    unsafe { with_exposed_provenance_mut::<Table>(l.table.get()).as_ref() }
}
/// `cache_ext_new`
#[cold]
fn new_table(l: &Local) -> &Table {
    // SAFETY: the size is not 0, and a new block may be written to.
    unsafe {
        let p = System.alloc(Layout::new::<Table>()).cast::<Table>();
        if p.is_null() {
            trap("out of memory\n");
        }
        p.write(Table::new());
        l.table.set(p.expose_provenance());
        if !l.attached.get() {
            attach(l);
        }
        &*p
    }
}

/// A block for a layout that `is_small`, or null.
#[inline(always)]
pub fn take(bytes: usize) -> *mut u8 {
    LOCAL.with(|l| {
        if bytes <= 16 {
            return take16(l);
        }
        let k = class_of(bytes);
        // `cache_take`
        let cell = match k {
            0 => &l.head32,
            1 => &l.head64,
            _ => match table_if_any(l) {
                Some(t) => &t.heads[k],
                None => return new_block(l, k),
            },
        };
        let head = cell.get();
        if head == 0 {
            return new_block(l, k);
        }
        // SAFETY: a block on the list belongs to this thread.
        unsafe {
            if SCRUB {
                take_scrubbed(head, k);
            }
            cell.set(next_of(head));
            if SCRUB {
                store(head, 0);
                store(head + 8, 0);
            }
        }
        with_exposed_provenance_mut(head)
    })
}
/// `box_alloc_16`
#[inline(always)]
fn take16(l: &Local) -> *mut u8 {
    let head = l.head16.get();
    if head == 0 {
        return refill16(l);
    }
    // SAFETY: as in `take`. These links are plain.
    l.head16.set(unsafe { load(head) });
    l.depth16.set(l.depth16.get().saturating_sub(1));
    with_exposed_provenance_mut(head)
}
#[cold]
fn refill16(l: &Local) -> *mut u8 {
    let t = table(l);
    let n = t.stash_n.get();
    if n > 0 {
        t.stash_n.set(n - 1);
        // SAFETY: the stash has `n` lists of `DEPTH16` blocks.
        l.head16.set(unsafe { load(t.stash.get() + (n - 1) * 8) });
        l.depth16.set(DEPTH16);
        // `take16` finds the list now.
        return take16(l);
    }
    let got = slab::take(t, BOX16);
    if got == 0 {
        return with_exposed_provenance_mut(host(HOST16));
    }
    if !SCRUB {
        let (head, depth) = slab::take_ahead(t, BOX16, AHEAD16);
        l.head16.set(head);
        l.depth16.set(depth);
    }
    with_exposed_provenance_mut(got)
}
/// `block_new`
#[cold]
#[inline(never)]
fn new_block(l: &Local, k: usize) -> *mut u8 {
    let got = if k < BOX16 {
        slab::take(table(l), k)
    } else {
        0
    };
    with_exposed_provenance_mut(if got == 0 { host(k) } else { got })
}

/// Takes back a block for a layout that `is_small`.
///
/// # Safety
/// The block came from [`take`] with `bytes` of the same class, and the caller gives it away.
#[inline(always)]
pub unsafe fn give(p: *mut u8, bytes: usize) {
    let addr = p.expose_provenance();
    // SAFETY: the caller promises it.
    LOCAL.with(|l| unsafe {
        if bytes <= 16 {
            give16(l, addr);
        } else {
            give_block(l, class_of(bytes), addr);
        }
    });
}
/// Whether [`resize`] takes a block with one layout to another (`buf_reallocs_flags`). One of them is small.
#[inline(always)]
pub const fn resizes(old: Layout, new: Layout) -> bool {
    let largest = SIZES[CLASSES - 2];
    !SCRUB
        && old.align() <= 16
        && old.size() > largest
        && new.size() > largest
        && crate::reallocs(old.size(), new.size())
}
/// `buf_resize_aligned`: a block that is on a list of its new class takes the contents over. Without one
/// the system resizes the old block, which it may do in place.
///
/// # Safety
/// The block came from `SmallHeap`, [`resizes`] holds for its layout and that of `size`, which have different
/// classes, and it is not used again unless this fails.
pub unsafe fn resize(block: *mut u8, old: usize, size: usize) -> *mut u8 {
    // SAFETY: a block of these sizes always comes from the system, with the size of its class if it has one.
    unsafe {
        if size <= MAX
            && LOCAL.with(|l| table_if_any(l).is_some_and(|t| t.heads[class_of(size)].get() != 0))
        {
            let new = take(size);
            std::ptr::copy_nonoverlapping(block, new, old.min(size));
            if old <= MAX {
                give(block, old);
            } else {
                System.dealloc(block, Layout::from_size_align_unchecked(old, 16));
            }
            return new;
        }
        let span = |bytes| {
            if bytes <= MAX {
                SIZES[class_of(bytes)]
            } else {
                bytes
            }
        };
        let new = System.realloc(
            block,
            Layout::from_size_align_unchecked(span(old), 16),
            span(size),
        );
        new.expose_provenance();
        new
    }
}
/// `buf_free_bytes`
///
/// # Safety
/// As for [`give`].
#[inline(always)]
unsafe fn give_block(l: &Local, k: usize, addr: usize) {
    // SAFETY: the block is free now, and the lists belong to this thread.
    unsafe {
        if k >= BOX16 {
            // The system made it, so this finds only mistakes.
            if holds(addr) {
                release(l, k, addr);
            }
            push(l, &table(l).heads[k], k, addr);
        } else {
            let cell = if k == 0 { &l.head32 } else { &l.head64 };
            if asks_for_owner() {
                give_shared(l, cell, k, addr);
            } else {
                push(l, cell, k, addr);
            }
        }
    }
}
/// `cache_give_small`: a block of another thread goes back at once.
///
/// # Safety
/// As for [`give`], and `cell` is the list of the class `k`.
#[inline(never)]
unsafe fn give_shared(l: &Local, cell: &Cell<usize>, k: usize, addr: usize) {
    if addr == cell.get() {
        trap(DOUBLE_FREE);
    }
    // SAFETY: the caller promises it.
    unsafe {
        if SCRUB && slab::holds_listed(k, addr, l.table.get()) {
            trap(DOUBLE_FREE);
        }
        if slab::cacheable(k, addr, l.table.get()) {
            push(l, cell, k, addr);
        } else {
            release(l, k, addr);
        }
    }
}
/// Puts a block on the list, or gives some back when the list is full.
///
/// # Safety
/// As for [`give_shared`].
#[inline(always)]
unsafe fn push(l: &Local, cell: &Cell<usize>, k: usize, addr: usize) {
    let head = cell.get();
    if addr == head {
        trap(DOUBLE_FREE);
    }
    // SAFETY: the caller promises it.
    unsafe {
        if SCRUB && list_holds(head, addr, DEPTH[k]) {
            trap(DOUBLE_FREE);
        }
        let depth = if head == 0 { 0 } else { depth_of(head) };
        if depth >= DEPTH[k] {
            // A block that goes back alone is scrubbed for its slab.
            return if k < BOX16 && !SCRUB {
                drain(l, cell, k, addr);
            } else {
                release(l, k, addr);
            };
        }
        if head == 0 && !l.attached.get() {
            attach(l);
        }
        put(k, addr, head, depth + 1);
    }
    cell.set(addr);
}
/// Makes `addr` the head of a list.
///
/// # Safety
/// `addr` is a free block of the class `k`.
#[inline(always)]
unsafe fn put(k: usize, addr: usize, next: usize, depth: usize) {
    let raw = link(addr, next);
    // SAFETY: the caller promises it, and a block has at least 32 bytes.
    unsafe {
        if SCRUB {
            scrub(addr + 16, addr + SIZES[k]);
        }
        store(addr, raw);
        store(addr + 8, if SCRUB { tag(raw) | depth } else { depth });
    }
}
/// `block_release`: for a block that this thread does not keep.
///
/// # Safety
/// As for [`give`].
#[cold]
#[inline(never)]
unsafe fn release(l: &Local, k: usize, addr: usize) {
    // SAFETY: the caller promises it.
    unsafe {
        if holds(addr) {
            if k >= BOX16 {
                trap(DOUBLE_FREE);
            }
            slab::give(k, addr, table_if_any(l));
        } else {
            System.dealloc(with_exposed_provenance_mut(addr), host_layout(k));
        }
    }
}
/// `cache_drain_and_push_small`: half of a full list goes back, and `addr` takes its place.
///
/// # Safety
/// As for [`give`], and `cell` is the list of the class `k`.
#[cold]
#[inline(never)]
unsafe fn drain(l: &Local, cell: &Cell<usize>, k: usize, addr: usize) {
    let mut popped = [0; DRAIN];
    let mut cur = cell.get();
    // SAFETY: the list belongs to this thread.
    unsafe {
        let mut before = depth_of(cur) + 1;
        for slot in &mut popped {
            let depth = depth_of(cur);
            // A list that has a block twice does not get shorter.
            if cur == addr || depth >= before {
                trap(DOUBLE_FREE);
            }
            before = depth;
            *slot = cur;
            cur = next_of(cur);
        }
        if cur == addr {
            trap(DOUBLE_FREE);
        }
        cell.set(cur);
        if slab::cacheable(k, addr, l.table.get()) {
            put(k, addr, cur, before);
            cell.set(addr);
        } else {
            release(l, k, addr);
        }
        slab::give_batch(k, table_if_any(l), &mut popped);
    }
}
/// `box_free_16`
///
/// # Safety
/// As for [`give`].
#[inline(always)]
unsafe fn give16(l: &Local, addr: usize) {
    let head = l.head16.get();
    if addr == head {
        trap(DOUBLE_FREE);
    }
    // SAFETY: as in `give_block`.
    unsafe {
        // `box_give_16_mt`. With `SCRUB` none is kept, because the slab checks all of its blocks
        // (`box_free_16_sanitized`).
        if asks_for_owner() && (SCRUB || !slab::cacheable(BOX16, addr, l.table.get())) {
            return release16(l, addr);
        }
        let depth = if head == 0 { 0 } else { l.depth16.get() };
        if depth >= DEPTH16 {
            return overflow16(l, addr);
        }
        if head == 0 && !l.attached.get() {
            attach(l);
        }
        store(addr, head);
        l.head16.set(addr);
        l.depth16.set(depth + 1);
    }
}
/// `box_release_16`
///
/// # Safety
/// As for [`give`].
#[cold]
#[inline(never)]
unsafe fn release16(l: &Local, addr: usize) {
    // SAFETY: the caller promises it.
    unsafe {
        if holds(addr) {
            slab::give(BOX16, addr, table_if_any(l));
        } else {
            free_host(BOX16, addr);
        }
    }
}
/// `box_overflow_16`: a full list is set aside as it is. When there are too many, half of it goes back.
///
/// # Safety
/// As for [`give`].
#[cold]
#[inline(never)]
unsafe fn overflow16(l: &Local, addr: usize) {
    let t = table(l);
    let n = t.stash_n.get();
    // SAFETY: the stash has room for `STASH` lists, and the blocks belong to this thread.
    unsafe {
        if n < STASH && slab::cacheable(BOX16, addr, t.id()) {
            if t.stash.get() == 0 {
                t.stash.set(
                    System
                        .alloc(Layout::new::<[usize; STASH]>())
                        .expose_provenance(),
                );
            }
            if t.stash.get() != 0 {
                store(t.stash.get() + n * 8, l.head16.get());
                t.stash_n.set(n + 1);
                store(addr, 0);
                l.head16.set(addr);
                l.depth16.set(1);
                return;
            }
        }
        drain16(t, l, addr, DRAIN16);
    }
}
/// `box_drain_and_push_16`: the first `count` blocks of the list go back, and `addr` takes their place.
///
/// # Safety
/// As for [`give`], and the list has at least `count` blocks.
unsafe fn drain16(t: &Table, l: &Local, addr: usize, count: usize) {
    let head = l.head16.get();
    // SAFETY: the list belongs to this thread. It is shortened before its blocks go.
    unsafe {
        let mut rest = head;
        for _ in 0..count {
            let next = load(rest);
            if rest == addr || next == rest || next & 15 != 0 {
                trap(DOUBLE_FREE);
            }
            rest = next;
        }
        if rest == addr {
            trap(DOUBLE_FREE);
        }
        l.head16.set(rest);
        l.depth16.set(l.depth16.get() - count);
        if slab::cacheable(BOX16, addr, t.id()) {
            store(addr, rest);
            l.head16.set(addr);
            l.depth16.set(l.depth16.get() + 1);
        } else {
            release16(l, addr);
        }
        let (mut walk, mut left) = (head, count);
        let mut popped = [0; BATCH16];
        while left > 0 {
            let n = left.min(BATCH16);
            for slot in &mut popped[..n] {
                *slot = walk;
                walk = load(walk);
            }
            left -= n;
            slab::give_batch(BOX16, Some(t), &mut popped[..n]);
        }
    }
}

/// `cache_block_intact`: with `SCRUB`, whether a block is as its free left it.
///
/// # Safety
/// The block is on a list of this thread.
unsafe fn intact(addr: usize, k: usize) -> bool {
    // SAFETY: the caller promises it.
    unsafe {
        let (raw, word) = (load(addr), load(addr + 8));
        let (next, depth) = (link(addr, raw), word & DEPTH_MASK);
        word == tag(raw) | depth
            && if next == 0 {
                depth == 1
            } else {
                depth >= 2 && next & 15 == 0 && next != addr && depth_of(next) + 1 == depth
            }
            && is_scrubbed(addr + 16, addr + SIZES[k])
    }
}
/// # Safety
/// As for `intact`.
#[cold]
unsafe fn take_scrubbed(addr: usize, k: usize) {
    // SAFETY: the caller promises it.
    if !unsafe { intact(addr, k) } {
        trap(USE_AFTER_FREE);
    }
}
/// `cache_holds`
///
/// # Safety
/// `head` begins a list of this thread.
#[cold]
unsafe fn list_holds(head: usize, addr: usize, most: usize) -> bool {
    let mut cur = head;
    for _ in 0..most {
        if cur == 0 || cur == addr {
            break;
        }
        // SAFETY: the caller promises it.
        cur = unsafe { next_of(cur) };
    }
    cur != 0 && cur == addr
}

/// `buf_flush`: gives back all that this thread keeps. Its blocks that are still out may be freed by any
/// thread later.
#[cfg(test)]
pub fn flush() {
    LOCAL.with(flush_local);
}
#[cold]
fn flush_local(l: &Local) {
    // SAFETY: the lists belong to this thread, and each is emptied before its blocks go.
    unsafe {
        let mut cur = l.head16.replace(0);
        l.depth16.set(0);
        release_chain(l, &mut cur);
        for k in 0..KINDS {
            let mut cur = match (k, table_if_any(l)) {
                (0, _) => l.head32.replace(0),
                (1, _) => l.head64.replace(0),
                (_, Some(t)) => t.heads[k].replace(0),
                (_, None) => 0,
            };
            while cur != 0 {
                if SCRUB {
                    take_scrubbed(cur, k);
                }
                let next = next_of(cur);
                release(l, k, cur);
                cur = next;
            }
        }
        let Some(t) = table_if_any(l) else { return };
        for i in 0..t.stash_n.replace(0) {
            let mut cur = load(t.stash.get() + i * 8);
            release_chain(l, &mut cur);
        }
        if t.stash.get() != 0 {
            System.dealloc(
                with_exposed_provenance_mut(t.stash.replace(0)),
                Layout::new::<[usize; STASH]>(),
            );
        }
        slab::abandon_all(t);
        let p = l.table.replace(0);
        System.dealloc(with_exposed_provenance_mut(p), Layout::new::<Table>());
    }
}
/// `box_release_chain_16`
///
/// # Safety
/// `cur` begins a list of blocks of 16 bytes that nobody else has.
unsafe fn release_chain(l: &Local, cur: &mut usize) {
    while *cur != 0 {
        // SAFETY: the caller promises it.
        unsafe {
            let next = load(*cur);
            release16(l, *cur);
            *cur = next;
        }
    }
}

#[cfg(test)]
#[path = "torture_tests.rs"]
mod torture_tests;
#[cfg(test)]
#[path = "cache_upstream_tests.rs"]
pub mod upstream_tests;
