//! What the rule of macOS is for, measured with the allocator in place. One test, because it looks
//! at the memory of the whole process.
#[global_allocator]
static HEAP: heme_alloc::Heap = heme_alloc::Heap;

/// The largest resident size so far, in bytes.
fn peak() -> usize {
    // SAFETY: `usage` is a local that the call fills.
    let usage = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        assert_eq!(libc::getrusage(libc::RUSAGE_SELF, &mut usage), 0);
        usage
    };
    let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
    usage.ru_maxrss as usize * unit
}

/// 100,000 rows of 72 bytes, each with a small vector: 7 MB that grow by doubling and are then
/// cut to their size, as a query of the SQL engine collects them.
fn round(seed: u64) -> u64 {
    let mut rows: Vec<([u64; 6], Vec<u64>)> = Vec::new();
    for i in 0..100_000 {
        rows.push(([i ^ seed; 6], vec![i; 4]));
    }
    rows.shrink_to_fit();
    rows.iter().map(|(a, b)| a[1] ^ b[3]).sum()
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no resident size")]
fn repeated_large_vectors_use_the_same_memory() {
    // Not the first round: allocators keep some blocks back until there are a few.
    (0..4).for_each(|i| assert_ne!(round(i), 1));
    let before = peak();
    (4..36).for_each(|i| assert_ne!(round(i), 1));
    let grown = peak() - before;
    // With the system's `realloc` this is 7 MB for every round on macOS 27, 220 MB in all.
    assert!(grown < 40 << 20, "{} MiB more after 32 rounds", grown >> 20);
}
