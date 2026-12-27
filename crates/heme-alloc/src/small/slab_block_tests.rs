//! The tests in `std/rt/buf_tests.blood` that are about blocks of slabs, under the names that they have there.
//! Several set the owner of a slab to `NOBODY`, which makes this thread another one for it.
use super::*;
use crate::SmallHeap as Heap;
use crate::small::cache::upstream_tests::*;
use crate::small::cache::{DEPTH, SIZES, flush, host};
use crate::small::raw::scrub;
use crate::small::slab_tests::{alone, on_thread};
use crate::small::trapped::expect_traps;
use std::alloc::{GlobalAlloc, Layout};
use std::ptr::with_exposed_provenance_mut;

const NOBODY: usize = 8;
const DRAIN: usize = 128;
const fn blocks_in_slab(k: usize) -> usize {
    (SLAB - HEADER) / block_bytes(k)
}
fn layout(k: usize) -> Layout {
    Layout::from_size_align(SIZES[k], 1).unwrap()
}
/// `buf_alloc_checked`
fn new(k: usize) -> usize {
    // SAFETY: the size is not 0.
    let p = unsafe { Heap.alloc(layout(k)) };
    assert!(!p.is_null());
    p.expose_provenance()
}
/// `buf_free_sized`
fn free(k: usize, addr: usize) {
    // SAFETY: every test frees each of its blocks once.
    unsafe { Heap.dealloc(with_exposed_provenance_mut(addr), layout(k)) };
}
fn take_blocks(k: usize, n: usize) -> Vec<usize> {
    (0..n).map(|_| new(k)).collect()
}
fn give_blocks(k: usize, blocks: &[usize]) {
    blocks.iter().for_each(|b| free(k, *b));
}
fn slab_now(k: usize) -> usize {
    with_table(|t| t.slabs[k][CUR].get())
}
/// `slab_ring_len`
fn ring_len(k: usize, list: usize) -> usize {
    let first = with_table(|t| t.slabs[k][list].get());
    let (mut n, mut s) = (0, first);
    while s != 0 {
        n += 1;
        s = word(s + NEXT);
        if s == first {
            break;
        }
    }
    n
}
fn word(addr: usize) -> usize {
    // SAFETY: the tests only ask for words of slabs that this thread owns.
    unsafe { load(addr) }
}
fn remote(s: usize) -> usize {
    // SAFETY: the slab is mapped.
    unsafe { load_atomic(s + REMOTE) }
}
fn set_owner(s: usize, owner: usize) {
    // SAFETY: as above.
    unsafe { store_atomic(s + OWNER, owner) };
}
fn is_listed(s: usize, b: usize, k: usize) -> bool {
    // SAFETY: as above.
    unsafe { listed(s, b, k) }
}
/// How many blocks of the slab were never handed out.
fn left(s: usize, k: usize) -> usize {
    (SLAB - word(s + BUMP)) / block_bytes(k)
}
fn me() -> usize {
    with_table(Table::id)
}

#[test]
fn the_32_and_64_byte_classes_carve_fresh_blocks_from_16_kib_slabs_in_the_slab_range() {
    alone(|| {
        for k in [0, 1] {
            let per = blocks_in_slab(k);
            let blocks = take_blocks(k, per + 1);
            let first = slab_of(blocks[0]);
            for b in &blocks[..per] {
                assert!(holds(*b) && b.is_multiple_of(SIZES[k]) && slab_of(*b) == first);
            }
            assert!(
                holds(blocks[per])
                    && slab_of(blocks[per]) != first
                    && slab_now(k) == slab_of(blocks[per])
            );
            assert!(ring_len(k, FULL) == 1 && word(first + OUT) == per);
            give_blocks(k, &blocks);
        }
        let other = host(2);
        assert!(!holds(other));
        free(2, other);
        flush();
        assert!(is_bare());
    });
}

#[test]
fn a_slab_lists_its_owners_frees_past_the_cache_hands_them_out_again_and_is_kept_once_all_are_back()
{
    alone(|| {
        let k = 0;
        let per = blocks_in_slab(k);
        let filler: Vec<usize> = (0..DEPTH[k]).map(|_| host(k)).collect();
        let filler2: Vec<usize> = (0..DRAIN).map(|_| host(k)).collect();
        let blocks = take_blocks(k, 2 * per + 1);
        give_blocks(k, &filler);
        assert_eq!(cached(k), DEPTH[k]);
        let s = slab_of(blocks[per]);
        let mine: Vec<usize> = blocks
            .iter()
            .copied()
            .filter(|b| slab_of(*b) == s)
            .collect();
        assert!(mine.len() == per && word(s + LIST) == FULL);
        free(k, mine[0]);
        if !SCRUB {
            give_blocks(k, &filler2);
        }
        assert!(word(s + FREE) == mine[0] && is_listed(s, mine[0], k));
        assert!(word(s + LIST) == AVAIL && ring_len(k, AVAIL) == 1);
        let drained = take_blocks(k, cached(k));
        assert_eq!(cached(k), 0);
        let rest = take_blocks(k, left(slab_now(k), k));
        let again = new(k);
        assert!(again == mine[0] && slab_now(k) == s && !is_listed(s, again, k));
        give_blocks(k, &drained);
        let full = ring_len(k, FULL);
        free(k, again);
        assert_eq!(word(s + LIST), CUR);
        give_blocks(k, &rest);
        give_blocks(k, &mine[1..]);
        // SAFETY: the blocks were just taken.
        let give_all = |all: Vec<usize>| all.into_iter().for_each(|b| unsafe { give_back(k, b) });
        give_all(take_blocks(k, cached(k)));
        assert!(slab_now(k) == s && word(s + OUT) == 0 && ring_len(k, FULL) <= full);
        blocks
            .iter()
            .filter(|b| slab_of(**b) != s)
            .for_each(|b| free(k, *b));
        if SCRUB {
            give_blocks(k, &filler2);
        }
        give_all(take_blocks(k, cached(k)));
        with_table(|t| assert!(t.kept_n.get() >= 1 && holds(t.kept.get())));
        flush();
        assert!(is_bare());
    });
}

#[test]
fn frees_from_another_thread_count_a_slab_empty_its_owner_carves_it_again_and_an_abandoned_slab_goes_to_whoever_frees_last()
 {
    alone(|| {
        let k = 1;
        let per = blocks_in_slab(k);
        // SAFETY: each block is given once.
        let give_all = |all: &[usize]| all.iter().for_each(|b| unsafe { give_asking(k, *b) });
        let filler = take_blocks(k, DEPTH[k]);
        let pad = take_blocks(k, left(slab_now(k), k));
        let blocks = take_blocks(k, per);
        let s = slab_of(blocks[0]);
        assert!(slab_of(blocks[per - 1]) == s && blocks[0] == s + HEADER);
        let extra = new(k);
        assert!(slab_of(extra) != s && word(s + LIST) == FULL);
        give_blocks(k, &filler);
        set_owner(s, NOBODY);
        give_all(&blocks);
        assert!(remote(s) == per && word(s + FREE) == 0 && word(s + OUT) == remote(s));
        set_owner(s, me());
        let drained = take_blocks(k, DEPTH[k]);
        let rest = take_blocks(k, left(slab_now(k), k));
        let fresh = new(k);
        assert!(fresh == s + HEADER && slab_now(k) == s && remote(s) == 0);
        let more = take_blocks(k, per - 1);
        give_blocks(k, &drained);
        with_table(|t| t.slabs[k][CUR].set(0));
        // SAFETY: the slab is this thread's and is on no list now.
        unsafe {
            abandon(s);
            assert!(load_atomic(s + OWNER) == 0 && remote(s).wrapping_add(per) == 0);
        }
        give_all(&more);
        assert!(remote(s) == usize::MAX && holds(fresh));
        give_all(&[fresh]);
        give_blocks(k, &rest);
        give_blocks(k, &pad);
        free(k, extra);
        flush();
        assert!(is_bare());
    });
}

/// `slab_worker`: texts in blocks of this allocator.
fn texts(job: usize) -> Vec<(usize, String)> {
    let mut all = vec![];
    for i in 0..600 {
        let text = format!("w{job}-{i}");
        let at = new(0);
        // SAFETY: the block has 32 bytes, which are more than the text.
        unsafe { with_exposed_provenance_mut::<u8>(at).copy_from(text.as_ptr(), text.len()) };
        all.push((at, text));
    }
    all
}
/// With `scrub` this is also `BLOOD_RT_SCRUB frees strings worker threads carved without reading their slabs'
/// bits`.
#[test]
fn strings_worker_threads_carve_read_back_and_free_on_the_caller_after_the_workers_end() {
    alone(|| {
        for (at, text) in (0..8).flat_map(|job| on_thread(move || texts(job))) {
            // SAFETY: the block has the text.
            let got = unsafe {
                std::slice::from_raw_parts(with_exposed_provenance_mut::<u8>(at), text.len())
            };
            assert_eq!(got, text.as_bytes());
            free(0, at);
        }
    });
}

/// A block that the list has no room for, so that its slab has it, and that slab.
#[cfg(feature = "scrub")]
fn listed_block() -> (usize, usize) {
    let filler = take_blocks(0, DEPTH[0]);
    let b = new(0);
    give_blocks(0, &filler);
    free(0, b);
    (b, slab_of(b))
}

#[cfg(feature = "scrub")]
#[test]
fn scrub_scrubs_a_block_its_slab_lists_and_finds_a_write_after_its_free() {
    alone(|| {
        let (b, s) = listed_block();
        // SAFETY: the slab is this thread's.
        let intact = || unsafe { block_intact(s, b, 0) };
        assert!(is_listed(s, b, 0) && intact());
        let was = word(b + 16);
        // SAFETY: the block is free, and what was in it comes back.
        unsafe {
            store(b + 16, was ^ 0x41 << 32);
            assert!(!intact());
            store(b + 16, was);
            let old = word(b);
            assert!(old == link(b, 0) && old != 0);
            store(b, 0);
            assert!(!intact());
            store(b, old);
        }
        assert!(intact());
    });
}

#[cfg(feature = "scrub")]
#[test]
fn scrub_sees_a_second_free_of_a_block_its_slab_already_lists_which_the_caches_list_misses() {
    alone(|| {
        let (b, s) = listed_block();
        assert!(is_listed(s, b, 0) && holds_listed(0, b, me()));
        assert!(
            !holds_listed(1, b, me())
                && !holds_listed(0, s + 8, me())
                && !holds_listed(15, b, me())
        );
        let other = host(0);
        assert!(!holds_listed(0, other, me()));
        // SAFETY: the slab is this thread's, and the block is new.
        unsafe {
            crate::small::cache::free_host(0, other);
            check_listed(s, 0);
        }
        let again = new(0);
        assert!(!holds_listed(0, again, me()));
        free(0, again);
    });
}

#[cfg(feature = "scrub")]
#[test]
fn scrubs_cache_level_double_free_check_reads_no_free_list_bits_of_a_slab_another_thread_owns() {
    alone(|| {
        let (b, s) = listed_block();
        assert!(is_listed(s, b, 0) && holds_listed(0, b, me()));
        set_owner(s, NOBODY);
        let found = holds_listed(0, b, me());
        set_owner(s, me());
        assert!(!found);
    });
}

/// `BLOOD_RT_SCRUB caches only a class-k block its own thread's slab carved`, and `cache_give rejects
/// foreign-thread slab blocks in plain mode while still caching own and host blocks`.
#[test]
fn cache_give_rejects_foreign_thread_slab_blocks_while_still_caching_own_and_host_blocks() {
    alone(|| {
        let at = chunk_new();
        assert_ne!(at, 0);
        let me = me();
        // SAFETY: the chunk is new. A slab of it has one block out, which is freed once.
        unsafe {
            let prepare = |s: usize, k: usize, owner: usize| {
                clear(s);
                store_atomic(s + CLASS, k + 1);
                store(s + LIST, CUR);
                store(s + OUT, 1);
                set_owner(s, owner);
                s + HEADER
            };
            let [s0, s1] = [at + SLAB, at + 2 * SLAB];
            for (s, k) in [(s0, 0), (s1, 1)] {
                let b = prepare(s, k, NOBODY);
                give_asking(k, b);
                assert!(cached(k) == 0 && remote(s) == 1 && remote_freed(s, b, k));
            }
            let b0 = prepare(s0, 0, me);
            assert!(cacheable(0, b0, me) && !cacheable(1, b0, me) && !cacheable(0, s0 + 8, me));
            assert!(cacheable(0, 8, me));
            give_asking(0, b0);
            assert!(cached(0) == 1 && head(0) == b0);
            clear_head(0);
            let other = host(0);
            assert!(!holds(other));
            give_asking(0, other);
            assert!(cached(0) == 1 && head(0) == other);
            store_atomic(at, 3);
            release(s0);
            release(s1);
            assert!(!cacheable(0, b0, me) && !cacheable(1, s1 + HEADER, me));
            chunk_drop(at, 1);
        }
    });
}

#[test]
fn a_32_byte_block_the_host_made_outside_the_slab_range_goes_back_to_the_host_never_to_a_slab() {
    alone(|| {
        let other = host(0);
        assert!(other != 0 && !holds(other));
        // SAFETY: the block is new.
        unsafe {
            store(other, 0);
            give_back(0, other);
        }
        flush();
    });
}

#[test]
fn cross_thread_worker_allocated_small_blocks_drop_to_owner_slabs_without_entering_caller_tls_cache()
 {
    alone(|| {
        // Each worker leaves two blocks of each class, so that its slabs outlive it.
        let outs: Vec<[usize; 4]> = (0..8)
            .map(|_| on_thread(|| [0, 0, 1, 1].map(new)))
            .collect();
        assert!(is_shared());
        flush();
        let pin = new(0);
        for pass in 0..2 {
            for out in &outs {
                free(0, out[pass]);
                free(1, out[2 + pass]);
                assert!(cached(0) == 0 && cached(1) == 0);
            }
        }
        let b = new(0);
        let s = slab_of(b);
        let before = remote(s);
        set_owner(s, NOBODY);
        free(0, b);
        set_owner(s, me());
        assert!(cached(0) == 0 && remote(s) == before + 1);
        free(0, pin);
        flush();
    });
}

#[test]
fn a_live_block_out_of_an_abandoned_slab_never_splices_into_this_threads_tls_cache() {
    alone(|| {
        let b = new(0);
        assert!(holds(b));
        unshare();
        flush();
        assert!(is_shared());
        free(0, b);
        assert_eq!(cached(0), 0);
        flush();
    });
}

#[test]
#[cfg_attr(miri, ignore = "Miri starts no other program")]
fn buf_free_bytes_plain_fast_path_traps_double_free_for_slab_blocks_freed_with_bytes_over_64() {
    let free_as = |bytes| {
        let p = with_exposed_provenance_mut(new(0));
        // SAFETY: this is the mistake that the test is about. It is found before the block is touched.
        unsafe { Heap.dealloc(p, Layout::from_size_align(bytes, 1).unwrap()) };
    };
    expect_traps(
        "small::slab::block_tests::buf_free_bytes_plain_fast_path_traps_double_free_for_slab_blocks_freed_with_bytes_over_64",
        DOUBLE_FREE.trim_end(),
        &[&|| free_as(128), &|| free_as(8192)],
    );
}

#[test]
fn a_medium_free_caches_a_host_block_between_two_slab_chunks() {
    alone(|| {
        let mut chunks = [(); 3].map(|()| chunk_new());
        assert!(chunks.iter().all(|c| *c != 0));
        chunks.sort_unstable();
        let [low, mid, high] = chunks;
        assert!(low + CHUNK <= mid && mid + CHUNK <= high);
        let (gap, block) = (mid + SLAB, low + SLAB + HEADER);
        chunk_mark(l2(mid), mid, false);
        assert!(in_range(gap) && !holds(gap));
        assert!(in_range(block) && holds(block));
        free(2, gap);
        assert!(cached(2) == 1 && head(2) == gap);
        with_table(|t| t.forget(2));
        chunk_mark(l2(mid), mid, true);
        for c in chunks {
            // SAFETY: no slab of the chunks is in use.
            unsafe {
                store_atomic(c, 1);
                chunk_drop(c, 1);
            }
        }
    });
}

#[test]
fn cache_drain_and_push_small_handles_overflow_host_only_lists_and_interleaved_slabs() {
    if SCRUB {
        return;
    }
    alone(|| {
        flush();
        // Blocks of the system, without a table.
        for k in [0, 1] {
            let all: Vec<usize> = (0..257).map(|_| host(k)).collect();
            give_blocks(k, &all);
            assert!(cached(k) == 129 && head(k) == all[256] && !has_table());
            let mut p = head(k);
            for depth in (1..=129).rev() {
                assert_eq!(word(p + 8), depth);
                p = link(p, word(p));
            }
            assert_eq!(p, 0);
            flush();
        }
        // A batch with blocks of the slabs s1, s2, and s1 again.
        let k = 1;
        let per = blocks_in_slab(k);
        let all = take_blocks(k, 3 * per);
        let (s1, s2) = (slab_of(all[0]), slab_of(all[per]));
        assert!(s1 != s2 && word(s1 + LIST) == FULL && word(s2 + LIST) == FULL);
        let of = |s| -> Vec<usize> { all.iter().copied().filter(|b| slab_of(*b) == s).collect() };
        let (b1, b2) = (of(s1), of(s2));
        let rest: Vec<usize> = all
            .iter()
            .copied()
            .filter(|b| ![s1, s2].contains(&slab_of(*b)))
            .collect();
        // SAFETY: each block is freed once.
        b2[..per - 1]
            .iter()
            .for_each(|b| unsafe { give_back(k, *b) });
        assert!(word(s2 + LIST) == AVAIL && word(s2 + OUT) == 1);
        let kept = with_table(|t| t.kept_n.get());
        let batch = DRAIN - 1;
        let pad = DRAIN - (per - batch);
        assert!(b1.len() == per && b2.len() == per && rest.len() > pad + 2 && cached(k) == 0);
        give_blocks(k, &b1[batch..]);
        give_blocks(k, &rest[..pad]);
        assert_eq!(cached(k), DRAIN);
        give_blocks(k, &b1[..batch / 2]);
        free(k, b2[per - 1]);
        give_blocks(k, &b1[batch / 2..batch]);
        assert_eq!(cached(k), 256);
        free(k, rest[pad]);
        assert!(cached(k) == 129 && head(k) == rest[pad]);
        assert_eq!(with_table(|t| t.kept_n.get()), kept + 1);
        assert!(word(s1 + LIST) == AVAIL && word(s1 + OUT) == per - batch);
        assert!(b1[..batch].iter().all(|b| is_listed(s1, *b, k)));
        give_blocks(k, &rest[pad + 1..]);
        flush();
        // A block of another thread comes to a full list.
        for shared in [false, true] {
            let fill: Vec<usize> = (0..256).map(|_| host(1)).collect();
            give_blocks(1, &fill);
            assert_eq!(cached(1), 256);
            let some = take_blocks(1, 257);
            give_blocks(1, &some[..256]);
            let other = some[256];
            let s = slab_of(other);
            let before = remote(s);
            if shared {
                crate::small::cache::share();
            } else {
                unshare();
            }
            set_owner(s, NOBODY);
            free(1, other);
            set_owner(s, me());
            // SAFETY: the slab is this thread's.
            assert!(unsafe { remote_freed(s, other, 1) } && remote(s) == before + 1);
            assert_ne!(head(1), other);
            flush();
            assert!(is_bare());
        }
    });
}

/// `slab_block_intact` after `scrub`, for a build without the feature.
#[test]
fn a_scrubbed_listed_block_is_intact_until_it_is_written_to() {
    alone(|| {
        let b = new(1);
        let s = slab_of(b);
        // SAFETY: the block is out, and the slab is this thread's.
        unsafe {
            give_back(1, b);
            scrub(b + 8, b + 64);
            assert!(block_intact(s, b, 1));
            store(b + 40, 1);
            assert!(!block_intact(s, b, 1));
            scrub(b + 8, b + 64);
        }
    });
}
