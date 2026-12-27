//! `std/rt/slab_tests.blood`, test by test, under the names that they have there.
use super::*;
use crate::small::raw::{PAGE, RELEASE, scrub};
use crate::small::slab_tests::alone;
use crate::small::trapped::expect_traps;

/// An owner that is no thread.
const NOBODY: usize = 8;

/// Gives `f` a new chunk.
fn with_chunk(f: impl FnOnce(usize) + Send) {
    alone(|| {
        let at = chunk_new();
        assert_ne!(at, 0);
        f(at);
    });
}
/// Sets how many slabs of the chunk are out.
fn count(at: usize, n: usize) {
    // SAFETY: the chunk is mapped.
    unsafe { store_atomic(at, n) };
}
fn counted(at: usize) -> usize {
    // SAFETY: as above.
    unsafe { load_atomic(at) }
}
fn done(at: usize) {
    count(at, 1);
    // SAFETY: no slab of it is in use.
    unsafe { chunk_drop(at, 1) };
}
fn slab(at: usize, i: usize) -> usize {
    at + i * SLAB
}
fn block(s: usize, i: usize, k: usize) -> usize {
    s + HEADER + i * block_bytes(k)
}
fn has_class(s: usize, k: usize) -> bool {
    // SAFETY: only slabs of mapped chunks are asked.
    unsafe { load_atomic(s + CLASS) == k + 1 }
}
/// An empty slab of the class `k`.
///
/// # Safety
/// It is a slab of a mapped chunk that is not in use.
unsafe fn prepare(s: usize, k: usize, owner: usize) {
    // SAFETY: the caller promises it.
    unsafe {
        clear(s);
        store_atomic(s + CLASS, k + 1);
        store_atomic(s + OWNER, owner);
    }
}

#[test]
fn a_slabs_remote_free_bits_mark_each_block_once_across_word_edges_and_a_reset_forgets_them() {
    with_chunk(|at| {
        let s = slab(at, 1);
        // SAFETY: only the header of an unused slab is written.
        unsafe {
            for w in 0..BIT_WORDS {
                store(s + REMOTE_BITS + (w << 3), 0xFFFF);
            }
            clear(s);
            let some = [62, 63, 499].map(|i| block(s, i, 0));
            assert!(some.iter().all(|b| !remote_freed(s, *b, 0)));
            assert!(some.iter().all(|b| !mark_remote(s, *b, 0)));
            assert!(some.iter().all(|b| remote_freed(s, *b, 0)));
            assert_eq!(load_atomic(s + REMOTE_BITS), 1 << 62 | 1 << 63);
            assert_eq!(load_atomic(s + REMOTE_BITS + 8), 0);
            assert_eq!(load_atomic(s + REMOTE_BITS + 56), 1 << 51);
            assert!(!remote_freed(s, block(s, 61, 0), 0));
            assert!(!mark_remote(s, block(s, 249, 1), 1) && remote_freed(s, block(s, 249, 1), 1));
            assert!(!mark_remote(s, block(s, 999, BOX16), BOX16));
            assert!(remote_freed(s, block(s, 999, BOX16), BOX16));
            clear(s);
            assert!(some.iter().all(|b| !remote_freed(s, *b, 0)));
            assert!(!mark_remote(s, some[1], 0) && mark_remote(s, some[1], 0));
            clear(s);
            assert!(!remote_freed(s, some[1], 0));
        }
        done(at);
    });
}

#[test]
fn a_slabs_remote_free_bits_mark_ask_and_hold_all_500_32b_and_1000_16b_blocks_with_no_carry() {
    with_chunk(|at| {
        let s = slab(at, 1);
        let words = |want: &dyn Fn(usize) -> usize| {
            // SAFETY: the words are in the header.
            (0..BIT_WORDS).all(|w| unsafe { load_atomic(s + REMOTE_BITS + (w << 3)) } == want(w))
        };
        // SAFETY: as in the test before.
        unsafe {
            for (k, blocks) in [(0, 500), (BOX16, 1000)] {
                clear(s);
                for b in (0..blocks).map(|i| block(s, i, k)) {
                    assert!(!mark_remote(s, b, k) && mark_remote(s, b, k) && remote_freed(s, b, k));
                }
                assert!(words(&|w| match blocks - (w * 64).min(blocks) {
                    left @ 0..64 => (1 << left) - 1,
                    _ => usize::MAX,
                }));
            }
            clear(s);
        }
        assert!(words(&|_| 0));
        done(at);
    });
}

#[test]
fn a_block_another_thread_freed_counts_as_freed_for_its_owner_and_listed_blocks_always_do() {
    with_chunk(|at| {
        let s = slab(at, 1);
        // SAFETY: as in the tests before.
        unsafe {
            clear(s);
            let (a, b) = (block(s, 0, 0), block(s, 1, 0));
            let freed = |x| listed(s, x, 0) || remote_freed(s, x, 0);
            assert!(!freed(a) && !freed(b));
            mark_remote(s, a, 0);
            assert!(freed(a));
            mark(s, b, 0, true);
            assert!(freed(b));
            clear(s);
            assert!(!freed(a) && !freed(b));
        }
        done(at);
    });
}

#[test]
fn a_zeroed_slab_header_names_no_class_so_a_class_0_free_of_a_released_slab_is_never_taken_as_one()
{
    with_chunk(|at| {
        let s = slab(at, 1);
        assert!((0..CLASSES).all(|k| !has_class(s, k)));
        for k in [0, 1] {
            // SAFETY: as in the tests before.
            unsafe { store_atomic(s + CLASS, k + 1) };
            assert!(has_class(s, k));
        }
        done(at);
    });
}

#[test]
fn a_chunk_lands_where_the_host_maps_it_aligned_in_range_and_holds_its_bit_only_while_mapped() {
    with_chunk(|at| {
        assert!(at.is_multiple_of(CHUNK) && at + CHUNK <= ADDRESS_LIMIT);
        assert!(in_range(at) && in_range(at + CHUNK - 1));
        assert_eq!(counted(at), CHUNK_SLABS);
        let first = block(slab(at, 1), 0, 0);
        assert!(holds(first) && holds(at + CHUNK - 8));
        let live = live_chunks();
        assert!((1..=CHUNKS).contains(&live));
        done(at);
        assert_eq!(holds(first), SCRUB);
        assert_eq!(live_chunks(), if SCRUB { live } else { live - 1 });
    });
}

#[test]
fn an_address_in_the_slab_range_whose_chunk_has_no_bit_is_no_slab_block() {
    with_chunk(|at| {
        let b = block(slab(at, 1), 0, 0);
        assert!(in_range(b) && holds(b));
        chunk_mark(l2(at), at, false);
        assert!(in_range(b) && !holds(b) && !holds(at));
        chunk_mark(l2(at), at, true);
        assert!(holds(b));
        assert!(
            [0, 8, ADDRESS_LIMIT + HEADER, usize::MAX - 15]
                .iter()
                .all(|a| !holds(*a))
        );
        done(at);
    });
}

#[test]
fn the_slab_radix_covers_48_bits_in_64_words_of_4_tib() {
    assert_eq!(L1_WORDS << L1_SHIFT, ADDRESS_LIMIT);
    assert_eq!((L2_BYTES << 3) << CHUNK_SHIFT, 1 << L1_SHIFT);
    assert_eq!(1 << CHUNK_SHIFT, CHUNK);
}

#[test]
fn under_scrub_a_foreign_free_of_a_block_its_owner_listed_is_a_double_free_not_a_scrub_fill() {
    with_chunk(|at| {
        let s = slab(at, 1);
        let b = block(s, 0, 0);
        // SAFETY: as in the tests before, and `b` is a block of the slab.
        unsafe {
            clear(s);
            store_atomic(s + OWNER, NOBODY);
            let freed = || listed(s, b, 0) || remote_freed(s, b, 0);
            assert!(!freed());
            mark(s, b, 0, true);
            store(b, link(b, 0));
            scrub(b + 8, b + 32);
            assert!(freed() && block_intact(s, b, 0));
            store_atomic(s + OWNER, 0);
            clear(s);
            assert!(!freed());
        }
        done(at);
    });
}

#[test]
fn a_listed_block_is_one_of_its_slabs_own_and_an_address_off_the_slab_reads_nothing() {
    with_chunk(|at| {
        let s = slab(at, 1);
        // SAFETY: as in the tests before.
        unsafe {
            clear(s);
            let b = block(s, 7, 0);
            assert!(!listed(s, b, 0));
            mark(s, b, 0, true);
            assert!(listed(s, b, 0) && !listed(s, block(s, 8, 0), 0));
            assert!(!listed(s, s - 8, 0) && !listed(s, s + HEADER - 32, 0));
            assert!(!listed(s, s + SLAB, 0) && !listed(s, s + SLAB * 0x400, 0));
            clear(s);
        }
        done(at);
    });
}

#[test]
fn a_release_asks_linux_for_madv_dontneed_4_and_darwin_for_madv_free_reusable_7() {
    assert_eq!(RELEASE, if cfg!(target_os = "macos") { 7 } else { 4 });
}

#[test]
fn a_chunk_every_slab_of_which_came_back_gives_its_mapping_back() {
    with_chunk(|at| {
        let first = block(slab(at, 1), 0, 0);
        // SAFETY: no slab of the chunk is in use.
        unsafe {
            chunk_drop(at, CHUNK_SLABS - 1);
            assert!(holds(first) && counted(at) == 1);
            chunk_drop(at, 1);
        }
        assert_eq!(holds(first), SCRUB);
    });
}

#[test]
fn a_released_slabs_header_names_no_class_and_no_owner_and_its_chunk_counts_it_gone() {
    with_chunk(|at| {
        let s = slab(at, 1);
        // SAFETY: as in the tests before.
        unsafe {
            store_atomic(s + CLASS, 2);
            store_atomic(s + OWNER, NOBODY);
            assert!(has_class(s, 1));
            count(at, 2);
            release(s);
            assert!(!has_class(s, 0) && !has_class(s, 1));
            assert!(load_atomic(s + OWNER) == 0 && !owned(s, NOBODY));
            assert_eq!(counted(at), 1);
            chunk_drop(at, 1);
        }
    });
}

#[test]
fn a_slabs_last_remote_free_releases_it_and_a_free_after_that_traps_double_free_with_no_class() {
    with_chunk(|at| {
        let (s, k) = (slab(at, 1), 1);
        let b = block(s, 2, k);
        // SAFETY: as in the tests before. The slab has one block out, which is freed once.
        unsafe {
            prepare(s, k, 0);
            store(s + OUT, 1);
            count(at, 2);
            assert!(!foreign(s, b, k));
            abandon(s);
            assert!(load_atomic(s + REMOTE) == usize::MAX && !foreign(s, b, k));
            give(k, b, None);
            assert!(!has_class(s, k) && counted(at) == 1);
            assert!(foreign(s, b, k) && foreign(s, b + block_bytes(k), k));
            chunk_drop(at, 1);
        }
    });
}

#[test]
fn an_abandoned_slabs_count_releases_it_only_at_zero_and_a_peers_free_leaves_its_header_alone() {
    with_chunk(|at| {
        let (s, k) = (slab(at, 1), 1);
        // SAFETY: as in the test before, with two blocks.
        unsafe {
            count(at, 2);
            prepare(s, k, 0);
            store(s + OUT, 2);
            abandon(s);
            assert_eq!(load_atomic(s + REMOTE), usize::MAX - 1);
            give(k, block(s, 0, k), None);
            assert!(has_class(s, k) && load_atomic(s + REMOTE) == usize::MAX && counted(at) == 2);
            give(k, block(s, 1, k), None);
            assert!(!has_class(s, k) && counted(at) == 1);
            chunk_drop(at, 1);
        }
    });
}

#[test]
fn a_slab_abandoned_with_every_block_already_back_releases_itself_not_one_free_short() {
    with_chunk(|at| {
        let (s, k) = (slab(at, 1), 1);
        // SAFETY: as in the tests before.
        unsafe {
            prepare(s, k, 0);
            store(s + OUT, 3);
            store_atomic(s + REMOTE, 3);
            count(at, 2);
            abandon(s);
            assert!(!has_class(s, k) && !owned(s, NOBODY) && foreign(s, block(s, 0, k), k));
            assert_eq!(counted(at), 1);
            chunk_drop(at, 1);
        }
    });
}

#[test]
fn under_scrub_a_chunk_that_went_back_stays_mapped_so_a_late_free_into_it_traps_instead_of_faulting()
 {
    with_chunk(|at| {
        let s = slab(at, 1);
        let b = block(s, 0, 0);
        // SAFETY: as in the tests before.
        unsafe {
            prepare(s, 0, 0);
            assert!(!foreign(s, b, 0));
            store_atomic(s + CLASS, 0);
            chunk_unmap(at, true);
            assert!(foreign(s, b, 0) && !owned(s, NOBODY) && !holds_listed(0, b, NOBODY));
            assert!(holds(b));
            chunk_unmap(at, false);
        }
    });
}

#[test]
fn a_plain_run_marks_a_block_a_peer_freed_so_one_block_freed_twice_cannot_empty_its_slab() {
    with_chunk(|at| {
        let (s, k) = (slab(at, 1), 1);
        // SAFETY: as in the tests before.
        unsafe {
            count(at, 2);
            prepare(s, k, 0);
            store(s + OUT, 2);
            abandon(s);
            let b = block(s, 0, k);
            assert!(!remote_freed(s, b, k));
            give(k, b, None);
            assert!(remote_freed(s, b, k));
            assert!(load_atomic(s + REMOTE) == usize::MAX && has_class(s, k));
            give(k, block(s, 1, k), None);
            assert!(!has_class(s, k) && counted(at) == 1);
            chunk_drop(at, 1);
        }
    });
}

#[test]
fn a_thread_the_host_refuses_a_chunk_is_spent_for_good_and_a_full_set_of_chunks_spends_nothing() {
    alone(|| {
        let t = Table::new();
        let live = LIVE.swap(CHUNKS, Ordering::AcqRel);
        assert!(!chunk_claim(&t) && !t.spent.get());
        assert!(chunk_new() == 0 && live_chunks() == CHUNKS);
        LIVE.store(live, Ordering::Release);
        t.spent.set(true);
        assert!(!chunk_claim(&t) && t.cursor.get() == 0 && t.limit.get() == 0);
    });
}

#[test]
fn the_slab_chunks_stay_under_a_stock_linux_hosts_vm_max_map_count() {
    const { assert!(CHUNKS <= 16384 && CHUNKS < 65530) };
}

#[test]
fn a_plain_run_hands_a_returned_chunks_range_back_to_the_host_and_a_scrub_run_never_does() {
    with_chunk(|at| {
        let s = slab(at, 1);
        // SAFETY: as in the tests before.
        unsafe { prepare(s, 0, 0) };
        done(at);
        assert_eq!(holds(block(s, 0, 0)), SCRUB);
    });
}

/// Without the feature `scrub` nothing is checked.
#[cfg(feature = "scrub")]
#[test]
fn slab_retire_slab_abandon_and_slab_abandon_all_run_scrub_checks_on_intact_listed_slabs() {
    with_chunk(|at| {
        let k = 0;
        let t = Table::new();
        let [s1, s2, s3] = [1, 2, 3].map(|i| slab(at, i));
        // SAFETY: as in the tests before. The slabs belong to `t`.
        unsafe {
            for s in [s1, s2, s3] {
                prepare(s, k, t.id());
                let b = pop(s, k);
                assert_eq!(b, block(s, 0, k));
                give_own(&t, s, k, b);
                assert!(listed(s, b, k) && block_intact(s, b, k));
            }
            count(at, 4);
            t.kept_n.set(KEEP);
            retire(&t, s1, k);
            t.kept_n.set(0);
            assert!(!has_class(s1, k));
            abandon(s2);
            assert!(!has_class(s2, k) && counted(at) == 2);
            retire(&t, s3, k);
            assert!(t.kept.get() == s3 && t.kept_n.get() == 1);
            abandon_all(&t);
            assert!(!has_class(s3, k) && counted(at) == 1);
            chunk_unmap(at, false);
        }
    });
}

#[test]
fn mixed_owner_and_remote_frees_keep_disjoint_bits_until_the_last_live_block_returns() {
    with_chunk(|at| {
        let (s, k) = (slab(at, 1), 0);
        let t = Table::new();
        // SAFETY: as in the tests before.
        unsafe {
            prepare(s, k, 0);
            let [b1, b2, b3] = [(); 3].map(|()| pop(s, k));
            store_atomic(s + OWNER, t.id());
            assert!(!empty(s));
            give_own(&t, s, k, b1);
            assert!(listed(s, b1, k) && !remote_freed(s, b1, k) && !empty(s));
            // Another thread frees `b2`.
            store_atomic(s + OWNER, NOBODY);
            give(k, b2, Some(&t));
            assert!(!listed(s, b2, k) && remote_freed(s, b2, k));
            assert!(load(s + OUT) == 2 && load_atomic(s + REMOTE) == 1 && !empty(s));
            store_atomic(s + OWNER, t.id());
            give_own(&t, s, k, b3);
            assert!(listed(s, b3, k) && !remote_freed(s, b3, k));
            assert!(load(s + OUT) == 1 && load_atomic(s + REMOTE) == 1 && empty(s));
        }
        done(at);
    });
}

#[test]
fn slab_listed_and_slab_block_intact_reject_header_self_cycle_bad_class_and_off_grid_pointers() {
    with_chunk(|at| {
        let s = at + CHUNK - SLAB;
        // SAFETY: as in the tests before. The two blocks are the last ones of the slab.
        unsafe {
            prepare(s, 0, 0);
            let (last, prev) = (s + SLAB - 32, s + SLAB - 64);
            for (b, next) in [(last, 0), (prev, last)] {
                mark(s, b, 0, true);
                store(b, link(b, next));
                scrub(b + 8, b + 32);
            }
            let edge = s + SLAB - 1;
            assert!(listed(s, last, 0));
            assert!(!listed(s, last + 1, 0) && !listed(s, edge, 0));
            assert!(!listed(s, last, CLASSES) && !listed(s, last, usize::MAX));
            assert!(!block_intact(s, edge, 0) && !block_intact(s, last, usize::MAX));
            assert!(block_intact(s, prev, 0));
            for bad in [s + 8, prev, last + 3, edge] {
                store(prev, link(prev, bad));
                assert!(!block_intact(s, prev, 0));
            }
            store(prev, link(prev, last));
            assert!(block_intact(s, prev, 0));
            clear(s);
        }
        done(at);
    });
}

#[test]
#[cfg_attr(miri, ignore = "Miri starts no other program")]
fn slab_give_own_traps_double_free_on_never_bumped_listed_and_remotely_freed_blocks() {
    let with_block = |f: &(dyn Fn(&Table, usize, usize) + Sync)| {
        with_chunk(|at| {
            let (s, t) = (slab(at, 1), Table::new());
            // SAFETY: as in the tests before.
            let b = unsafe {
                prepare(s, 0, t.id());
                pop(s, 0)
            };
            assert_eq!(b, block(s, 0, 0));
            f(&t, s, b);
        });
    };
    expect_traps(
        "small::slab::upstream_tests::slab_give_own_traps_double_free_on_never_bumped_listed_and_remotely_freed_blocks",
        DOUBLE_FREE.trim_end(),
        &[
            // The block behind `b` was never handed out.
            // SAFETY: each of these mistakes is found before anything is written to a block.
            &|| with_block(&|t, s, b| unsafe { give_own(t, s, 0, b + 32) }),
            &|| {
                // SAFETY: as above. With a second block out, only the bits tell.
                with_block(&|t, s, b| unsafe {
                    pop(s, 0);
                    give_own(t, s, 0, b);
                    give_own(t, s, 0, b);
                });
            },
            &|| {
                // SAFETY: as above.
                with_block(&|t, s, b| unsafe {
                    mark_remote(s, b, 0);
                    give_own(t, s, 0, b);
                });
            },
        ],
    );
}

#[test]
fn slab_can_madvise_requires_a_non_zero_aligned_power_of_two_page_size_at_most_slab_bytes() {
    let base = 0x20_0000;
    let next = base + SLAB;
    let good = [
        (base, 4096),
        (next, 4096),
        (base + 4096, 4096),
        (base, 8192),
        (base, 16384),
        (next, 16384),
    ];
    assert!(good.iter().all(|(a, page)| can_advise(*a, *page)));
    let bad = [
        (base + 1, 4096),
        (base + 8, 4096),
        (base + 4095, 4096),
        (base + 4096, 8192),
        (base + 4096, 16384),
        (base + 8192, 16384),
        (next - 1, 16384),
        (base, 32768),
        (base, 65536),
        (next, 65536),
        (base, 2_097_152),
        (1 << 63, 1 << 63),
        (base, 0),
        (base, 3),
        (base, 4097),
        (base, 6144),
        (base, 12288),
        (base, 24576),
        (base, usize::MAX),
        (0, 4096),
        (0, 16384),
        (0, 0),
    ];
    assert!(bad.iter().all(|(a, page)| !can_advise(*a, *page)));
    let page = page_size();
    assert!(page >= 4096 && page.is_power_of_two());
    assert!(PAGE.load(Ordering::Relaxed) == page && page_size() == page);
}

#[test]
fn slab_release_skips_per_slab_madvise_on_64_kib_pages_and_still_reclaims_the_chunk() {
    with_chunk(|at| {
        let (s0, s1) = (slab(at, 4), slab(at, 5));
        assert!(s0.is_multiple_of(65536));
        let real = page_size();
        let tags = [0xCAFE_BABE_1234_5678, 0xDEAD_BEEF_9ABC_DEF0];
        // SAFETY: as in the tests before.
        unsafe {
            for (s, k, owner, tag) in [(s0, 1, 8, tags[0]), (s1, 0, 16, tags[1])] {
                store(s + HEADER, tag);
                store_atomic(s + CLASS, k + 1);
                store_atomic(s + OWNER, owner);
            }
            count(at, 3);
            PAGE.store(65536, Ordering::Relaxed);
            release(s0);
            PAGE.store(real, Ordering::Relaxed);
            assert!(!has_class(s0, 0) && !has_class(s0, 1) && load_atomic(s0 + OWNER) == 0);
            assert!(load(s0 + HEADER) == tags[0] && load(s1 + HEADER) == tags[1]);
            assert!(has_class(s1, 0) && load_atomic(s1 + OWNER) == 16 && counted(at) == 2);
            release(s1);
            assert!(!has_class(s1, 0) && !has_class(s1, 1) && load_atomic(s1 + OWNER) == 0);
            if cfg!(all(target_os = "linux", not(miri))) {
                assert_eq!(load(s1 + HEADER), if real <= SLAB { 0 } else { tags[1] });
            }
            assert_eq!(counted(at), 1);
            chunk_drop(at, 1);
        }
        assert_eq!(holds(s0 + HEADER), SCRUB);
    });
}

#[test]
fn slab_keep_limit_scales_proportionally_and_owned_is_cleared_on_exit() {
    alone(|| {
        let cases = [
            (0, KEEP),
            (KEEP * 4, KEEP),
            (KEEP * 4 + 4, KEEP + 1),
            (2048, 512),
            (KEEP_MAX * 4, KEEP_MAX),
            (usize::MAX, KEEP_MAX),
        ];
        assert!(
            cases
                .iter()
                .all(|(owned, want)| keep_limit(*owned) == *want)
        );

        let t = Table::new();
        let s0 = page(&t);
        assert!(s0 != 0 && t.owned.get() == 1);
        // SAFETY: the slab is new and belongs to `t`.
        unsafe { prepare(s0, 0, 0) };
        t.owned.set(2048);
        t.kept_n.set(KEEP);
        // SAFETY: as above.
        unsafe { retire(&t, s0, 0) };
        assert_eq!(
            (t.kept.get(), t.kept_n.get(), t.owned.get()),
            (s0, KEEP + 1, 2048)
        );
        let s1 = page(&t);
        assert_eq!((s1, t.kept_n.get(), t.owned.get()), (s0, KEEP, 2048));
        // At the limit it goes back.
        t.kept_n.set(512);
        // SAFETY: as above.
        unsafe { retire(&t, s1, 0) };
        assert_eq!(
            (t.kept.get(), t.kept_n.get(), t.owned.get()),
            (0, 512, 2047)
        );
        abandon_all(&t);
        assert!(
            t.owned.get() == 0 && t.kept_n.get() == 0 && t.cursor.get() == 0 && t.limit.get() == 0
        );
        assert!(t.slabs.iter().flatten().all(|c| c.get() == 0));
    });
}
