//! The tests of the list of 16-byte blocks in `std/rt/slab_tests.blood`, and those in `buf_tests.blood` and
//! `buf_realloc_tests.blood` that are about blocks and not about `Vec` or `str`, under the names that they have
//! there. With `scrub` the list of 16-byte blocks stays empty.
use super::*;
use crate::SmallHeap as Heap;
use crate::small::slab_tests::alone;
use crate::small::trapped::expect_traps;

fn list() -> (usize, usize) {
    LOCAL.with(|l| (l.head16.get(), l.depth16.get()))
}
fn stashed() -> usize {
    LOCAL.with(|l| table(l).stash_n.get())
}
fn new() -> usize {
    let addr = take(16).expose_provenance();
    assert!(addr >= 16 && addr & 15 == 0);
    addr
}
fn free(addr: usize) {
    // SAFETY: every test frees each of its blocks once.
    unsafe { give(with_exposed_provenance_mut(addr), 16) };
}
fn write(addr: usize, a: usize, b: usize) {
    // SAFETY: the block belongs to the test and has 16 bytes.
    unsafe {
        store(addr, a);
        store(addr + 8, b);
    }
}
fn has(addr: usize, a: usize, b: usize) -> bool {
    // SAFETY: as in `write`.
    unsafe { load(addr) == a && load(addr + 8) == b }
}

#[test]
fn slab_class_box16_carves_1000_blocks_per_slab_drains_the_4096_deep_list_and_flushes_cleanly() {
    alone(|| {
        let blocks: Vec<usize> = (0..5000)
            .map(|i| {
                let p = new();
                write(p, i ^ 0xA5A5_5A5A_1234_5678, !i);
                p
            })
            .collect();
        for (i, p) in blocks.iter().enumerate() {
            assert!(has(*p, i ^ 0xA5A5_5A5A_1234_5678, !i));
        }
        blocks.into_iter().for_each(free);
        if !SCRUB {
            let (head, depth) = list();
            assert!(head >= 16 && depth > 0 && depth <= DEPTH16);
            let before = stashed();
            assert!(before >= 1);
            // More than the list has, so that it takes one from the stash.
            let held: Vec<usize> = (0..depth + 500)
                .map(|i| {
                    let p = new();
                    write(p, i ^ 0x1234_5678_9ABC_DEF0, i);
                    p
                })
                .collect();
            assert_eq!(stashed(), before - 1);
            assert_eq!(list().1, DEPTH16 - 500);
            for (i, p) in held.into_iter().enumerate() {
                assert!(has(p, i ^ 0x1234_5678_9ABC_DEF0, i));
                free(p);
            }
        }
        (0..128).for_each(|_| free(new()));
        flush();
        assert_eq!(list(), (0, 0));
    });
}

#[test]
fn box_drain_and_push_16_drains_a_chunk_to_slab_and_updates_the_depth() {
    if SCRUB {
        return;
    }
    // A pool worker drains 128 blocks, and the main thread 2048.
    for (all, first, count) in [(300, 256, 128), (2200, 2100, DRAIN16)] {
        alone(|| {
            let blocks: Vec<usize> = (0..all).map(|_| new()).collect();
            let before = list().1;
            blocks[..first].iter().copied().for_each(free);
            let depth = before + first;
            assert_eq!(list().1, depth);
            // SAFETY: the block is freed once, and the list is long enough.
            LOCAL.with(|l| unsafe { drain16(table(l), l, blocks[first], count) });
            assert_eq!(list(), (blocks[first], depth - count + 1));
            blocks[first + 1..].iter().copied().for_each(free);
            flush();
            assert_eq!(list(), (0, 0));
        });
    }
}

/// `cache_count`
pub fn cached(k: usize) -> usize {
    LOCAL.with(|l| {
        let head = match k {
            0 => l.head32.get(),
            1 => l.head64.get(),
            _ => table(l).heads[k].get(),
        };
        if head == 0 {
            return 0;
        }
        // SAFETY: the list belongs to this thread.
        unsafe { depth_of(head) }
    })
}
/// `cache_head`
pub fn head(k: usize) -> usize {
    LOCAL.with(|l| match k {
        0 => l.head32.get(),
        1 => l.head64.get(),
        _ => table(l).heads[k].get(),
    })
}
/// Forgets the list of a small class.
pub fn clear_head(k: usize) {
    LOCAL.with(|l| [&l.head32, &l.head64][k].set(0));
}
/// Whether the thread keeps nothing (`TLS_BUF_EXT == 0`).
pub fn is_bare() -> bool {
    LOCAL.with(|l| {
        l.table.get() == 0 && l.head32.get() == 0 && l.head64.get() == 0 && l.head16.get() == 0
    })
}
pub fn has_table() -> bool {
    LOCAL.with(|l| l.table.get() != 0)
}
pub fn with_table<T>(f: impl FnOnce(&Table) -> T) -> T {
    LOCAL.with(|l| f(table(l)))
}
/// `cache_give` for a small class, as it is with more than one thread.
///
/// # Safety
/// As for [`give`].
pub unsafe fn give_asking(k: usize, addr: usize) {
    // SAFETY: the caller promises it.
    LOCAL.with(|l| unsafe { give_shared(l, [&l.head32, &l.head64][k], k, addr) });
}
/// `block_release`
///
/// # Safety
/// As for [`give`].
pub unsafe fn give_back(k: usize, addr: usize) {
    // SAFETY: the caller promises it.
    LOCAL.with(|l| unsafe { release(l, k, addr) });
}
pub fn is_shared() -> bool {
    SHARED.load(Ordering::Relaxed)
}
/// As if there were only one thread.
pub fn unshare() {
    SHARED.store(false, Ordering::Relaxed);
}
fn layout(bytes: usize) -> Layout {
    Layout::from_size_align(bytes, 1).unwrap()
}
/// A block with a pattern in it.
fn filled(bytes: usize) -> *mut u8 {
    // SAFETY: the size is not 0, and the block has it.
    unsafe {
        let p = Heap.alloc(layout(bytes));
        (0..bytes).for_each(|i| p.add(i).write(i as u8 ^ 0x5A));
        p
    }
}
fn matches(p: *mut u8, bytes: usize) -> bool {
    // SAFETY: the callers know that the block has as many bytes.
    (0..bytes).all(|i| unsafe { p.add(i).read() } == i as u8 ^ 0x5A)
}
fn drop_block(p: *mut u8, bytes: usize) {
    // SAFETY: every test frees each of its blocks once, with its size.
    unsafe { Heap.dealloc(p, layout(bytes)) };
}
fn grow(p: *mut u8, old: usize, new: usize) -> *mut u8 {
    // SAFETY: as in `drop_block`.
    unsafe { Heap.realloc(p, layout(old), new) }
}

#[test]
fn class_of_and_alloc_size_agree_across_all_fifteen_size_classes() {
    assert_eq!((class_of(0), class_of(1)), (0, 0));
    for (k, size) in SIZES.into_iter().enumerate() {
        assert_eq!(class_of(size), k);
        assert!(k == 0 || class_of(SIZES[k - 1] + 1) == k);
    }
    assert!(is_small(layout(4104)) && !is_small(layout(4105)) && !is_small(layout(65536)));
}

#[test]
fn class_of_and_alloc_size_agree_exhaustively() {
    for bytes in 0..=MAX {
        let k = class_of(bytes);
        assert!(SIZES[k] >= bytes && (k == 0 || SIZES[k - 1] < bytes));
    }
}

#[test]
fn every_class_allocates_and_frees_its_exact_usable_capacity_symmetrically() {
    alone(|| {
        for (k, size) in SIZES.into_iter().enumerate() {
            let p = filled(size);
            let before = cached(k);
            drop_block(p, size);
            assert_eq!(cached(k), before + 1);
            let again = filled(size);
            assert_eq!(again, p);
            drop_block(again, size);
        }
        flush();
    });
}

#[test]
fn a_class_hands_blocks_back_to_the_host_past_buf_cache_depth_and_buf_flush_drains_it() {
    alone(|| {
        let n = DEPTH[0] + 100;
        let all: Vec<*mut u8> = (0..n).map(|_| filled(32)).collect();
        all.into_iter().for_each(|p| drop_block(p, 32));
        assert_eq!(cached(0), if SCRUB { DEPTH[0] } else { n - DRAIN });
        flush();
        LOCAL.with(|l| assert!(l.head32.get() == 0 && l.table.get() == 0));
    });
}

#[test]
fn every_classs_cache_depth_spends_its_byte_budget_202_kib_a_thread_in_all() {
    let budgets = [
        8192, 16384, 9216, 6656, 17408, 6400, 16896, 6272, 16640, 12416, 16512, 12352, 16448,
        12320, 32832,
    ];
    assert_eq!(std::array::from_fn(|k| DEPTH[k] * SIZES[k]), budgets);
    assert_eq!(budgets.iter().sum::<usize>(), 206_944);
}

#[test]
fn sub_4kib_host_blocks_regrow_by_realloc_across_classes_2_to_14_and_uncached_sizes_with_bytes_intact()
 {
    alone(|| {
        let sizes = [
            16, 17, 24, 25, 32, 33, 56, 57, 64, 65, 120, 121, 128, 129, 248, 249, 256, 257, 504,
            505, 512, 513, 1016, 1017, 1024, 1025, 2040, 2041, 2048, 2049, 4088, 4089, 4095, 4096,
            4097, 8191, 8192, 8193,
        ];
        let mut p = filled(sizes[0]);
        for w in sizes.windows(2) {
            p = grow(p, w[0], w[1]);
            assert!(matches(p, w[0]));
            // SAFETY: the block has the new size.
            (w[0]..w[1]).for_each(|i| unsafe { p.add(i).write(i as u8 ^ 0x5A) });
        }
        for w in sizes.windows(2).rev() {
            p = grow(p, w[1], w[0]);
            assert!(matches(p, w[0]));
        }
        drop_block(p, sizes[0]);
    });
}

#[test]
fn realloc_eligibility_starts_past_slab_class_1_and_refuses_over_aligned_items_and_scrub() {
    let ask = |old, new, align| {
        let of = |bytes| Layout::from_size_align(bytes, align).unwrap();
        resizes(of(old), of(new)) && resizes(of(new), of(old))
    };
    assert!(!ask(64, 128, 1) && !ask(64, 65, 8) && !ask(32, 128, 1));
    for (old, new) in [
        (65, 104),
        (104, 105),
        (136, 137),
        (264, 265),
        (4104, 4105),
        (72, 9000),
        (1000, 2000),
    ] {
        assert_eq!(ask(old, new, 16), !SCRUB);
        assert!(!ask(old, new, 32) && !ask(old, new, 64));
    }
}

/// The lists as in the upstream test. The counters of allocations and the word behind a block do not exist here.
#[test]
fn sub_4kib_resize_swaps_into_a_warm_head_across_classes_2_to_14() {
    if SCRUB {
        return;
    }
    // Frees a block of the class to have it on the list.
    let warm = |k: usize| {
        let p = filled(SIZES[k]);
        drop_block(p, SIZES[k]);
        p
    };
    alone(|| {
        for (k, size) in SIZES.into_iter().enumerate().take(KINDS - 1).skip(2) {
            flush();
            let old = filled(size);
            let head = warm(k + 1);
            let new = grow(old, size, size + 1);
            assert!(new == head && matches(new, size));
            assert_eq!(filled(size), old);
            drop_block(old, size);
            drop_block(new, size + 1);
        }
        // The same class: the block stays, and so does the list.
        flush();
        let old = filled(68);
        let head = warm(2);
        assert_eq!(grow(old, 68, 72), old);
        assert_eq!(filled(72), head);
        drop_block(head, 72);
        drop_block(old, 72);
        // A full list of the old class: the block goes back to the system.
        flush();
        let old = filled(392);
        let head = warm(8);
        let hold: Vec<*mut u8> = (0..DEPTH[7]).map(|_| filled(392)).collect();
        let top = hold[DEPTH[7] - 1];
        hold.into_iter().for_each(|p| drop_block(p, 392));
        let new = grow(old, 392, 393);
        assert!(new == head && matches(new, 392));
        let next = filled(392);
        assert!(next == top && next != old);
        drop_block(next, 392);
        drop_block(new, 393);
        // From a block that has no class.
        flush();
        let old = filled(5000);
        let head = warm(6);
        let new = grow(old, 5000, 208);
        assert!(new == head && matches(new, 208));
        drop_block(new, 208);
    });
}

#[test]
#[cfg_attr(miri, ignore = "Miri starts no other program")]
fn str_free_val_traps_double_free_on_duplicate_heads_and_slab_owned_mismatches() {
    let twice = |bytes| {
        let p = filled(bytes);
        drop_block(p, bytes);
        drop_block(p, bytes);
    };
    expect_traps(
        "small::cache::upstream_tests::str_free_val_traps_double_free_on_duplicate_heads_and_slab_owned_mismatches",
        DOUBLE_FREE.trim_end(),
        &[
            &|| twice(72),
            &|| twice(32),
            // A block of a slab with the wrong size.
            &|| drop_block(filled(32), 72),
        ],
    );
}

fn word(addr: usize, at: usize) -> usize {
    // SAFETY: the tests only ask for words of blocks that they know.
    unsafe { load(addr + at) }
}
#[cfg(feature = "scrub")]
fn set(addr: usize, at: usize, to: usize) {
    // SAFETY: as in `word`.
    unsafe { store(addr + at, to) }
}

#[test]
fn free_list_links_encode_both_the_next_block_and_the_null_tail_with_the_slot_page() {
    let slot = 0x1234_5678_9000;
    for next in [0, 0x1234_5678_9020] {
        let raw = link(slot, next);
        assert!(raw != next && link(slot, raw) == next);
        assert_ne!(link(slot + 4096, raw), next);
    }
    assert_eq!(link(slot, 0), slot >> 12);
}

#[test]
fn plain_cache_reuses_encoded_links_across_inline_and_extended_classes() {
    alone(|| {
        for (k, size) in SIZES.into_iter().enumerate() {
            let (a, b) = (filled(size), filled(size));
            drop_block(a, size);
            drop_block(b, size);
            assert_eq!(word(a.addr(), 0), a.addr() >> 12);
            assert_eq!(word(b.addr(), 0), link(b.addr(), a.addr()));
            let (first, second) = (filled(size), filled(size));
            assert!(first == b && second == a && cached(k) == 0);
            drop_block(first, size);
            drop_block(second, size);
        }
    });
}

#[test]
fn rt_scrub_fill_writes_0xdd_across_a_block() {
    let mut block = [0x11_usize; 4];
    let at = (&raw mut block).expose_provenance();
    // SAFETY: the array has 32 bytes, and it is only read after this.
    unsafe {
        scrub(at, at + 32);
        assert!(is_scrubbed(at, at + 32));
        assert_eq!((&raw const block).read(), [0xDDDD_DDDD_DDDD_DDDD; 4]);
    }
}

#[cfg(feature = "scrub")]
#[test]
fn scrub_keeps_the_cache_on_scrubs_past_the_link_words_and_finds_a_write_after_free() {
    alone(|| {
        let b = filled(32);
        drop_block(b, 32);
        let at = b.addr();
        assert_eq!(cached(0), 1);
        // SAFETY: the block is on the list of this thread.
        let good = |at, k| unsafe { intact(at, k) };
        assert!(word(at, 16) == 0xDDDD_DDDD_DDDD_DDDD && word(at, 24) == 0xDDDD_DDDD_DDDD_DDDD);
        assert!(good(at, 0));
        // SAFETY: the size is not 0.
        let again = unsafe { Heap.alloc(layout(32)) };
        assert!(again == b && cached(0) == 0 && word(at, 0) == 0 && word(at, 8) == 0);
        drop_block(again, 32);
        let old = word(at, 16);
        set(at, 16, old ^ 0x41 << 32);
        assert!(!good(at, 0));
        set(at, 16, old);
        let big = filled(4104);
        drop_block(big, 4104);
        assert!(cached(14) == 1 && good(big.addr(), 14));
        set(big.addr(), 4096, 1);
        assert!(!good(big.addr(), 14));
        set(big.addr(), 4096, 0xDDDD_DDDD_DDDD_DDDD);
    });
}

#[cfg(feature = "scrub")]
#[test]
fn scrub_finds_a_second_free_of_a_cached_block_and_a_write_into_its_link_words() {
    alone(|| {
        let (a, b) = (filled(32), filled(32));
        drop_block(a, 32);
        drop_block(b, 32);
        let (a, b) = (a.addr(), b.addr());
        // SAFETY: both blocks are on the list of this thread.
        let good = |at| unsafe { intact(at, 0) };
        // SAFETY: as above.
        let holds = |at| unsafe { list_holds(head(0), at, DEPTH[0]) };
        assert!(head(0) == b && holds(a) && holds(b) && good(a) && good(b));
        assert!(!holds(std::ptr::from_ref(&a).addr()));
        let (a_word, b_word) = (word(a, 8), word(b, 8));
        set(a, 0, 0);
        assert!(!good(a));
        set(a, 0, link(a, 0));
        for raw in [0, a, 0x4141] {
            set(b, 0, raw);
            assert!(!good(b));
        }
        set(b, 0, link(b, a));
        set(b, 8, b_word + 5);
        assert!(!good(b));
        set(b, 8, b_word);
        set(a, 8, 0);
        assert!(!good(a));
        set(a, 8, a_word);
        assert!(good(a) && good(b));
    });
}

#[test]
fn cache_depth_mask_fits_buf_cache_depth_tightly_in_9_bits_and_cache_link_tag_covers_bits_9_to_63()
{
    assert_eq!(DEPTH_MASK, 511);
    let most = *DEPTH.iter().max().unwrap();
    assert!(most == 256 && most > DEPTH_MASK >> 1);
    assert_eq!((tag(0), tag(1), tag(15)), (0, 1 << 9, 15 << 9));
    assert_eq!(tag(usize::MAX) & DEPTH_MASK, 0);
    assert_eq!((tag(1 << 55), tag(1 << 63)), (1 << 9, 1 << 17));
    let sample = 0xDEAD_BEEF_CAFE_BABE;
    assert_eq!(tag(sample) & DEPTH_MASK, 0);
    assert!((0..64).all(|bit| tag(sample ^ 1 << bit) != tag(sample)));
    let packed = tag(5) | most;
    assert!(packed & DEPTH_MASK == most && packed ^ most == 5 << 9);
    #[cfg(feature = "scrub")]
    alone(|| {
        let a = filled(32);
        drop_block(a, 32);
        let old = word(a.addr(), 8);
        // SAFETY: the block is on the list of this thread.
        let good = || unsafe { intact(a.addr(), 0) };
        for bit in 9..13 {
            set(a.addr(), 8, old ^ 1 << bit);
            assert!(!good());
        }
        set(a.addr(), 8, old);
        assert!(good());
    });
}

/// `buf_alloc_zeroed_buf zeroes pre-dirtied cached blocks across every total from 8 through 65`,
/// `a large zeroed buf_filled block reads zero fresh and after a dirty owner freed it`, and
/// `a zeroed buf_filled block zeroes a cached block a freed owner dirtied`.
#[test]
fn a_zeroed_block_reads_zero_fresh_and_after_a_dirty_owner_freed_it() {
    alone(|| {
        let step = if cfg!(miri) { 8 } else { 1 };
        for bytes in (8..=65)
            .step_by(step)
            .chain([488, if cfg!(miri) { 4200 } else { 32768 }])
        {
            for _ in 0..2 {
                // SAFETY: the size is not 0, and the block has it.
                unsafe {
                    let z = Heap.alloc_zeroed(layout(bytes));
                    assert!(
                        z.addr().is_multiple_of(16) && (0..bytes).all(|i| z.add(i).read() == 0)
                    );
                    z.write_bytes(0xAA, bytes);
                    Heap.dealloc(z, layout(bytes));
                }
            }
        }
    });
}

#[test]
fn a_plain_mode_free_puts_its_block_at_the_class_head() {
    alone(|| {
        for unshared in [true, false] {
            let other = filled(32);
            let p = filled(32);
            if unshared {
                unshare();
            }
            let before = head(0);
            drop_block(p, 32);
            assert!(head(0) == p.addr() && word(p.addr(), 0) == link(p.addr(), before));
            assert_ne!(before, p.addr());
            drop_block(other, 32);
        }
    });
}

#[test]
fn buf_free_bytes_class_2_and_up_overflow_releases_excess_host_blocks_while_respecting_depth_cap() {
    alone(|| {
        for k in [3, 6] {
            let all: Vec<*mut u8> = (0..DEPTH[k] + 12).map(|_| filled(SIZES[k])).collect();
            all.into_iter().for_each(|p| drop_block(p, SIZES[k]));
            assert_eq!(cached(k), DEPTH[k]);
        }
    });
}

#[test]
fn buf_flush_is_idempotent_across_slab_and_extended_caches() {
    alone(|| {
        flush();
        // A block of the system on a small list needs no table.
        // SAFETY: the block is new and has 32 bytes.
        unsafe { give(with_exposed_provenance_mut(host(0)), 32) };
        assert!(!has_table() && head(0) != 0);
        flush();
        assert!(is_bare());
        [32, 64, 128]
            .map(|n| (filled(n), n))
            .into_iter()
            .for_each(|(p, n)| drop_block(p, n));
        assert!(has_table());
        flush();
        assert!(is_bare());
        flush();
        assert!(is_bare());
        drop_block(filled(32), 32);
        flush();
        assert!(is_bare());
    });
}
