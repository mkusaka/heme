//! Helper of `tests/glibc.rs`: says what glibc does with large blocks in a process of its own.
//!
//! The limits are only set while there is one thread. The test harness runs every test in a second
//! thread, even with `--test-threads=1`, so a test cannot look at them itself.
#[global_allocator]
static HEAP: heme_alloc::Heap = heme_alloc::Heap;

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn main() {
    const MIB: usize = 1 << 20;
    if std::env::args().nth(1).as_deref() == Some("thread-first") {
        // It stays until the program ends.
        std::thread::spawn(std::thread::park);
    }
    if std::env::args().nth(1).as_deref() == Some("pool-first") {
        heme_alloc::threads_start();
    }
    // SAFETY: `mallinfo2` has no preconditions.
    let mappings = || unsafe { libc::mallinfo2() }.hblks;
    let mapped = [MIB, 16 * MIB, 40 * MIB].map(|size| {
        let before = mappings();
        let block = std::hint::black_box(vec![1u8; size]);
        let after = mappings();
        drop(block);
        after > before
    });
    // Page faults of 64 vectors of 8 MiB that grow from 64 KiB, one after the other.
    let faults = || {
        let mut u = std::mem::MaybeUninit::<libc::rusage>::zeroed();
        // SAFETY: the pointer is to a `rusage`, for which zeroes are a valid value.
        unsafe {
            libc::getrusage(libc::RUSAGE_SELF, u.as_mut_ptr());
            u.assume_init().ru_minflt
        }
    };
    let before = faults();
    for _ in 0..64 {
        let mut v = Vec::with_capacity(64 << 10);
        while v.len() < 8 * MIB {
            v.extend_from_slice(&[1u8; 4096]);
        }
        std::hint::black_box(v);
    }
    println!("mapped {mapped:?}");
    println!("faults {}", faults() - before);
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn main() {
    println!("only glibc has these limits");
}
