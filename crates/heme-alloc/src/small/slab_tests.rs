//! What programs see of the caches and slabs. The upstream tests are in `slab_upstream_tests.rs`,
//! `cache_upstream_tests.rs`, and `torture_tests.rs`.
use crate::SmallHeap as Heap;
use crate::small::cache::MAX;
use crate::small::cache::flush;
use crate::small::slab::{BOX16, HEADER, block_bytes, holds, live_chunks, slab_of};
use std::alloc::{GlobalAlloc, Layout};
use std::sync::Mutex;

/// Runs a test on a thread of its own, one after the other: the number of mapped chunks is that of the whole
/// process. When the thread is gone, all chunks are.
pub fn alone(f: impl FnOnce() + Send) {
    static ALONE: Mutex<()> = Mutex::new(());
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    let before = live_chunks();
    on_thread(f);
    if !crate::small::SCRUB {
        assert_eq!(live_chunks(), before, "a chunk was not given back");
    }
}
/// A block that is freed by whoever drops it.
struct Block(*mut u8, usize);
// SAFETY: a block has one owner, and any thread may free it.
unsafe impl Send for Block {}
impl Block {
    fn new(bytes: usize) -> Block {
        let layout = Layout::from_size_align(bytes, 1).unwrap();
        // SAFETY: the size is not 0.
        let p = unsafe { Heap.alloc(layout) };
        assert!(!p.is_null() && p.addr() % 16 == 0);
        // SAFETY: the block has `bytes` bytes.
        unsafe { p.write_bytes(bytes as u8, bytes) };
        Block(p, bytes)
    }
    fn addr(&self) -> usize {
        self.0.addr()
    }
    fn check(&self) {
        // SAFETY: `new` or `grow` has written all of it.
        let b = unsafe { std::slice::from_raw_parts(self.0, self.1) };
        assert!(
            b.iter().all(|x| *x == b[0]),
            "a block of {} bytes was changed",
            self.1
        );
    }
    fn grow(&mut self, bytes: usize) {
        self.check();
        let layout = Layout::from_size_align(self.1, 1).unwrap();
        // SAFETY: the block has this layout, and all of the new one is written to.
        unsafe {
            let first = *self.0;
            self.0 = Heap.realloc(self.0, layout, bytes);
            let kept = self.1.min(bytes);
            assert!((0..kept).all(|i| *self.0.add(i) == first));
            self.0.write_bytes(bytes as u8, bytes);
        }
        self.1 = bytes;
    }
}
impl Drop for Block {
    fn drop(&mut self) {
        self.check();
        // SAFETY: the block came from `Heap` with this layout and is not used again.
        unsafe { Heap.dealloc(self.0, Layout::from_size_align(self.1, 1).unwrap()) };
    }
}
/// Runs on a thread of its own, which has given everything back when this returns.
pub fn on_thread<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| s.spawn(f).join().unwrap())
}
type Job<'a> = Box<dyn FnOnce() + Send + 'a>;
/// Runs each job on a thread and waits until the threads are gone. The end of a scope only waits for the jobs.
fn threads<'a>(jobs: impl IntoIterator<Item = Job<'a>>) {
    std::thread::scope(|s| {
        let all: Vec<_> = jobs.into_iter().map(|job| s.spawn(job)).collect();
        all.into_iter().for_each(|t| t.join().unwrap());
    });
}
/// Fewer rounds for Miri, and for ThreadSanitizer, which says so with `HEME_FEW`.
const fn few(n: usize) -> usize {
    if cfg!(miri) {
        n / 400 + 2
    } else if option_env!("HEME_FEW").is_some() {
        n / 10 + 2
    } else {
        n
    }
}

#[test]
fn the_small_classes_carve_fresh_blocks_from_slabs_at_multiples_of_their_size() {
    alone(|| {
        on_thread(|| {
            for (bytes, k) in [(16, BOX16), (32, 0), (64, 1)] {
                let all: Vec<Block> = (0..few(3000)).map(|_| Block::new(bytes)).collect();
                for b in &all {
                    assert!(
                        holds(b.addr())
                            && b.addr() % block_bytes(k) == 0
                            && b.addr() - slab_of(b.addr()) >= HEADER
                    );
                }
            }
            assert!(!holds(Block::new(65).addr()) && !holds(Block::new(MAX + 1).addr()));
        });
    });
}

#[test]
fn a_freed_block_is_the_next_one() {
    alone(|| {
        on_thread(|| {
            for bytes in [1, 16, 17, 32, 33, 64, 65, 4104] {
                let (_other, b) = (Block::new(bytes), Block::new(bytes));
                let addr = b.addr();
                drop(b);
                assert_eq!(Block::new(bytes).addr(), addr, "{bytes}");
            }
        });
    });
}

#[test]
fn realloc_keeps_the_contents_in_every_class_and_past_it() {
    alone(|| {
        on_thread(|| {
            let sizes = [
                1, 16, 17, 32, 40, 64, 65, 72, 73, 500, 4104, 4105, 70_000, 4000, 64, 9, 33,
            ];
            let mut b = Block::new(3);
            for bytes in sizes {
                b.grow(bytes);
            }
            let layout = Layout::from_size_align(48, 8).unwrap();
            // SAFETY: the blocks have this layout.
            unsafe {
                let p = Heap.alloc(layout);
                p.write_bytes(7, 48);
                Heap.dealloc(p, layout);
                let z = Heap.alloc_zeroed(layout);
                assert!((0..48).all(|i| *z.add(i) == 0));
                Heap.dealloc(z, layout);
            }
        });
    });
}

#[test]
fn a_chunk_every_slab_of_which_came_back_gives_its_mapping_back() {
    alone(|| {
        let before = live_chunks();
        on_thread(|| {
            let all: Vec<Block> = (0..few(40_000)).map(|_| Block::new(64)).collect();
            assert!(live_chunks() > before);
            drop(all);
            flush();
            flush();
            // It can be used again after that.
            drop(Block::new(64));
        });
    });
}

#[test]
fn an_abandoned_slab_goes_to_whoever_frees_last() {
    alone(|| {
        let before = live_chunks();
        let all: Vec<Block> = on_thread(|| {
            [16, 32, 64, 100]
                .into_iter()
                .flat_map(|n| (0..few(2000)).map(move |_| Block::new(n)))
                .collect()
        });
        assert!(live_chunks() > before);
        on_thread(move || drop(all));
    });
}

#[test]
fn frees_from_another_thread_count_a_slab_empty_and_its_owner_carves_it_again() {
    alone(|| {
        on_thread(|| {
            let before = live_chunks();
            for _ in 0..few(200) {
                let all: Vec<Block> = (0..few(2000)).map(|_| Block::new(32)).collect();
                threads([Box::new(move || drop(all)) as Job]);
            }
            // Without it, 200 rounds of 64 KB would take 12 chunks.
            assert!(live_chunks() <= before + 3, "{}", live_chunks() - before);
        });
    });
}

#[test]
fn the_list_of_16_bytes_overflows_into_a_stash() {
    alone(|| {
        on_thread(|| {
            for _ in 0..2 {
                let all: Vec<Block> = (0..few(20_000)).map(|_| Block::new(16)).collect();
                let mut addrs: Vec<usize> = all.iter().map(Block::addr).collect();
                addrs.sort_unstable();
                addrs.dedup();
                assert_eq!(addrs.len(), all.len());
            }
        });
    });
}

fn size(x: &mut u64) -> usize {
    *x = x
        .wrapping_mul(0x5851_f42d_4c95_7f2d)
        .wrapping_add(0x1405_7b7e_f767_814f);
    let n = (*x >> 33) as usize;
    match n % 8 {
        0..3 => n / 8 % 16 + 1,
        3..5 => n / 8 % 64 + 1,
        5 | 6 => n / 8 % 600 + 1,
        _ => n / 8 % 6000 + 1,
    }
}

/// Values of random sizes that live for random times, on some threads that also exchange them.
#[test]
fn random_blocks_keep_their_contents() {
    alone(|| {
        let shared: Vec<Mutex<Vec<Block>>> = (0..4).map(|_| Mutex::new(vec![])).collect();
        let shared = &shared;
        threads((1..5u64).map(|seed| {
            Box::new(move || {
                let mut x = seed;
                let mut mine: Vec<Block> = vec![];
                for i in 0..few(100_000) {
                    let n = size(&mut x);
                    match n % 7 {
                        0..3 => mine.push(Block::new(n)),
                        3 | 4 if !mine.is_empty() => drop(mine.swap_remove(n % mine.len())),
                        5 if !mine.is_empty() => {
                            let at = n % mine.len();
                            let to = size(&mut x);
                            mine[at].grow(to);
                        }
                        _ if i % 64 == 0 => {
                            std::mem::swap(&mut mine, &mut shared[n % 4].lock().unwrap())
                        }
                        _ => {}
                    }
                }
            }) as Job
        }));
    });
}

/// What another destructor of a thread allocates and frees after the lists were flushed goes back as well.
#[test]
fn a_thread_that_still_allocates_while_it_ends_gives_everything_back() {
    alone(|| {
        struct Late(Vec<Block>);
        impl Drop for Late {
            fn drop(&mut self) {
                self.0.extend((0..100).map(|_| Block::new(32)));
            }
        }
        thread_local!(static LATE: std::cell::RefCell<Option<Late>> = const { std::cell::RefCell::new(None) });
        on_thread(|| {
            LATE.set(Some(Late(vec![Block::new(64)])));
            flush();
        });
    });
}
