//! `std/rt/slab_torture_tests.blood`: threads that free each other's blocks and end meanwhile. The upstream
//! tests run in a child process. Here they run one after the other, and the number of mapped chunks has to be
//! what it was before.
use super::*;
use crate::SmallHeap as Heap;
use crate::small::slab::{HEADER, KEEP, SLAB, block_bytes, keep_limit, live_chunks};
use crate::small::slab_tests::alone;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Blocks of the classes 0 and 1 in a slab.
const PER_SLAB: [usize; 2] = [
    (SLAB - HEADER) / block_bytes(0),
    (SLAB - HEADER) / block_bytes(1),
];

#[derive(Clone, Copy, PartialEq)]
enum Spec {
    Class0,
    Class1,
    Mix,
}
use Spec::{Class0, Class1, Mix};
const SPECS: [Spec; 3] = [Class0, Class1, Mix];

/// `st_spec`: size and alignment of the block `i`.
fn spec(mode: Spec, i: usize) -> (usize, usize) {
    match mode {
        Class0 => ([1, 8, 16, 24, 32][i % 5], 1),
        Class1 => [(33, 1), (40, 1), (48, 64), (56, 1), (64, 1)][i % 5],
        Mix => [
            (1, 1),
            (8, 1),
            (24, 1),
            (24, 64),
            (32, 1),
            (48, 1),
            (56, 64),
            (128, 1),
            (256, 128),
            (4096, 1),
            (8192, 64),
        ][i % 11],
    }
}
fn pattern(seed: usize, off: usize) -> usize {
    ((seed | 1) ^ 0x9E37_79B9_7F4A_7C15).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ off.wrapping_mul(0x94D0_49BB_1331_11EB)
}
fn seed(round: usize, owner: usize, i: usize) -> usize {
    (round + 1).wrapping_mul(0x1000_0000_01B3)
        ^ (owner + 17).wrapping_mul(0x517C_C1B7_2722_0A95)
        ^ i
}

/// Where threads leave their blocks for each other.
struct Slots(Vec<AtomicUsize>);
impl Slots {
    fn new(n: usize) -> Slots {
        Slots((0..n).map(|_| AtomicUsize::new(0)).collect())
    }
    fn put(&self, at: usize, (bytes, align): (usize, usize), seed: usize) {
        let layout = Layout::from_size_align(bytes, align).unwrap();
        // SAFETY: the size is not 0, and the block has it.
        unsafe {
            let p = Heap.alloc(layout);
            assert!(!p.is_null() && p.addr().is_multiple_of(align.max(16)));
            assert_eq!(holds(p.addr()), bytes <= 64 && align <= 16);
            checked(bytes).for_each(|i| p.add(i).write(byte(seed, i)));
            self.0[at].store(p.expose_provenance(), Ordering::Relaxed);
        }
    }
    /// Checks a block and frees it. It does nothing when the block is gone.
    fn take(&self, at: usize, (bytes, align): (usize, usize), seed: usize) {
        let addr = self.0[at].swap(0, Ordering::Relaxed);
        if addr == 0 {
            return;
        }
        let p: *mut u8 = with_exposed_provenance_mut(addr);
        // SAFETY: `put` made the block with this layout. The swap gives it to one thread only, and a barrier or
        // the end of the other thread comes between the two.
        unsafe {
            assert!(checked(bytes).all(|i| p.add(i).read() == byte(seed, i)));
            Heap.dealloc(p, Layout::from_size_align(bytes, align).unwrap());
        }
    }
}
/// The bytes that are written and read again: all of them, and for Miri a few.
fn checked(bytes: usize) -> impl Iterator<Item = usize> {
    (0..bytes).step_by(if cfg!(miri) { bytes.div_ceil(2) } else { 1 })
}
fn byte(seed: usize, i: usize) -> u8 {
    pattern(seed, i & !7).to_le_bytes()[i & 7]
}
/// Runs `job` on `n` threads and waits until they are gone.
fn run(n: usize, job: impl Fn(usize) + Sync) {
    let job = &job;
    std::thread::scope(|s| {
        let all: Vec<_> = (0..n).map(|id| s.spawn(move || job(id))).collect();
        all.into_iter().for_each(|t| t.join().unwrap());
    });
}
/// `st_assert_live`
fn same_chunks(before: isize) {
    assert!(SCRUB || live_chunks() == before);
}
/// Miri takes a few threads.
fn counts(all: &[usize]) -> Vec<usize> {
    let most = if cfg!(miri) { 3 } else { 64 };
    let mut some: Vec<usize> = all.iter().map(|n| *n.min(&most)).collect();
    some.dedup();
    some
}

/// `st_worker_ring`: each thread frees the blocks of its neighbour, and in some rounds every fourth of its own.
#[test]
fn slab_torture_ring_cross_thread_churn_across_1_to_64_threads() {
    alone(|| {
        let before = live_chunks();
        let stride = PER_SLAB[0] + 16;
        for n in counts(&[1, 2, 4, 8, 16, 32, 64]) {
            let (slots, gate) = (Slots::new(n * stride), Barrier::new(n));
            run(n, |id| {
                let rounds = [
                    (Class0, stride, false),
                    (Class0, stride, true),
                    (Class1, PER_SLAB[1] + 16, true),
                    (Mix, 132, false),
                ];
                for (round, (mode, batch, mixed)) in rounds.into_iter().enumerate() {
                    for i in 0..batch {
                        slots.put(id * stride + i, spec(mode, i), seed(round, id, i));
                    }
                    gate.wait();
                    for i in 0..batch {
                        let own = n > 1 && mixed && i % 4 == 0;
                        let from = if own { id } else { (id + 1) % n };
                        slots.take(from * stride + i, spec(mode, i), seed(round, from, i));
                    }
                    gate.wait();
                }
            });
            same_chunks(before);
        }
    });
}

#[test]
fn slab_torture_mpsc_and_spmc_cross_thread_churn_across_8_16_and_64_threads() {
    alone(|| {
        let before = live_chunks();
        for n in counts(&[8, 16, 64]) {
            // `st_worker_mpsc`: one thread frees what all others have made.
            let stride = PER_SLAB[0] + 16;
            let (slots, gate) = (Slots::new(n * stride), Barrier::new(n));
            run(n, |id| {
                for (r, mode) in SPECS.into_iter().enumerate() {
                    let batch = [stride, PER_SLAB[1] + 16, 44][r];
                    if id > 0 {
                        for i in 0..batch {
                            slots.put(id * stride + i, spec(mode, i), seed(r + 10, id, i));
                        }
                    }
                    gate.wait();
                    if id == 0 {
                        for (from, i) in (1..n).flat_map(|from| (0..batch).map(move |i| (from, i)))
                        {
                            slots.take(from * stride + i, spec(mode, i), seed(r + 10, from, i));
                        }
                    }
                    gate.wait();
                }
            });
            same_chunks(before);
            // `st_worker_spmc`: neighbours in a slab are freed by different threads.
            let takers = n - 1;
            let total = [(takers * 64).max(1040), (takers * 64).max(540), takers * 22];
            let (slots, gate) = (Slots::new(total[0]), Barrier::new(n));
            run(n, |id| {
                for (r, mode) in SPECS.into_iter().enumerate() {
                    if id == 0 {
                        (0..total[r]).for_each(|i| slots.put(i, spec(mode, i), seed(r + 20, 0, i)));
                    }
                    gate.wait();
                    if id > 0 {
                        for i in (id - 1..total[r]).step_by(takers) {
                            slots.take(i, spec(mode, i), seed(r + 20, 0, i));
                        }
                    }
                    gate.wait();
                }
            });
            same_chunks(before);
        }
    });
}

#[test]
fn slab_torture_owner_abandons_before_and_during_remote_frees() {
    /// `st_abandon_spec`: some blocks of each kind, one kind after the other.
    fn kinds(n: [usize; 3]) -> Vec<(usize, usize)> {
        (0..3)
            .flat_map(|k| (0..n[k]).map(move |i| spec(SPECS[k], i)))
            .collect()
    }
    alone(|| {
        let before = live_chunks();
        // The owner is gone when the others begin.
        let all = kinds(if cfg!(miri) {
            [PER_SLAB[0] + 17, 20, 11]
        } else {
            [2 * PER_SLAB[0] + 17, 2 * PER_SLAB[1] + 13, 66]
        });
        for (round, takers) in counts(&[1, 8, 16]).into_iter().enumerate() {
            let slots = Slots::new(all.len());
            let seed = |i| seed(round + 30, 0, i);
            run(1, |_| {
                (0..all.len()).for_each(|i| slots.put(i, all[i], seed(i)));
                (0..all.len())
                    .step_by(10)
                    .for_each(|i| slots.take(i, all[i], seed(i)));
            });
            assert!(live_chunks() > before);
            run(takers, |id| {
                (id..all.len())
                    .step_by(takers)
                    .for_each(|i| slots.take(i, all[i], seed(i)));
            });
            same_chunks(before);
        }
        // The owner ends while 8 others free.
        let all = kinds(if cfg!(miri) {
            [PER_SLAB[0] + 16, 20, 11]
        } else {
            [4 * PER_SLAB[0] + 16, 4 * PER_SLAB[1] + 16, 66]
        });
        // Miri follows every step of 9 threads, so one round has to do.
        for round in 0..if cfg!(miri) { 1 } else { 3 } {
            let (slots, gate) = (Slots::new(all.len()), Barrier::new(9));
            let seed = |i| seed(round + 40, 0, i);
            run(9, |id| {
                if id == 0 {
                    (0..all.len()).for_each(|i| slots.put(i, all[i], seed(i)));
                    gate.wait();
                    (0..all.len())
                        .step_by(4)
                        .for_each(|i| slots.take(i, all[i], seed(i)));
                } else {
                    gate.wait();
                    let mine = (id - 1..all.len()).step_by(8).filter(|i| i % 4 != 0);
                    mine.for_each(|i| slots.take(i, all[i], seed(i)));
                }
            });
            same_chunks(before);
        }
    });
}

/// `st_run_spike_waves`: each thread fills `slabs` slabs, frees them all, and keeps at most its limit.
fn spikes(threads: usize, slabs: usize, limit: usize, waves: usize) {
    alone(|| {
        let before = live_chunks();
        let mut first = None;
        for wave in 0..waves {
            let gate = Barrier::new(threads);
            run(threads, |id| {
                let layout = Layout::from_size_align(56, 1).unwrap();
                let tag = |i| seed(wave + 50, id, i);
                let blocks: Vec<*mut usize> = (0..slabs * PER_SLAB[1])
                    .map(|i| {
                        // SAFETY: the block has 7 words and is aligned to 16.
                        unsafe {
                            let p = Heap.alloc(layout).cast::<usize>();
                            assert!(p.addr().is_multiple_of(16) && holds(p.addr()));
                            p.write(tag(i));
                            p.add(6).write(tag(i) ^ 0x5555_5555_AAAA_AAAA);
                            p
                        }
                    })
                    .collect();
                gate.wait();
                let kept = || LOCAL.with(|l| (table(l).owned.get(), table(l).kept_n.get()));
                assert_eq!(kept(), (slabs, 0));
                assert_eq!(keep_limit(slabs), limit);
                for (i, p) in blocks.into_iter().enumerate() {
                    // SAFETY: as above, and each block is freed once.
                    unsafe {
                        assert!(
                            p.read() == tag(i) && p.add(6).read() == tag(i) ^ 0x5555_5555_AAAA_AAAA
                        );
                        Heap.dealloc(p.cast(), layout);
                    }
                }
                let (owned, kept) = kept();
                assert!(kept <= limit);
                assert!(limit <= KEEP || kept == limit && owned < 300);
            });
            same_chunks(before);
            // ThreadSanitizer (`HEME_FEW`) has memory of its own for every address that was ever used.
            if !SCRUB
                && option_env!("HEME_FEW").is_none()
                && let Some(now) = resident()
            {
                let first = *first.get_or_insert(now);
                assert!(
                    wave + 1 < waves || now <= first + (16 << 20),
                    "{first} {now}"
                );
            }
        }
    });
}
/// `std.perf.rss_bytes`
#[cfg(target_os = "macos")]
fn resident() -> Option<usize> {
    // SAFETY: the structure is plain numbers, and the call gets its size.
    unsafe {
        let mut info: libc::proc_taskinfo = std::mem::zeroed();
        let size = size_of_val(&info) as i32;
        let at = (&raw mut info).cast();
        let got = libc::proc_pidinfo(libc::getpid(), libc::PROC_PIDTASKINFO, 0, at, size);
        (got == size).then_some(info.pti_resident_size as usize)
    }
}
#[cfg(not(target_os = "macos"))]
fn resident() -> Option<usize> {
    let all = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: usize = all.split(' ').nth(1)?.parse().ok()?;
    Some(pages * crate::small::raw::page_size())
}

#[test]
#[cfg_attr(miri, ignore = "a million blocks")]
fn slab_torture_single_thread_spike_waves_exceed_slab_keep_limit_and_reclaim_on_flush() {
    spikes(1, 1028, 257, 4);
}

#[test]
#[cfg_attr(miri, ignore = "a million blocks")]
fn slab_torture_concurrent_4_thread_spike_waves_hold_256_slab_floor_and_reclaim() {
    spikes(4, 260, KEEP, 3);
}
