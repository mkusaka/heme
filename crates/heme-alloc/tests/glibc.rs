//! The limits of glibc with the allocator in place. They are only set while there is one thread, so
//! the test runs this program again without the threads of the harness.
#![cfg(all(target_os = "linux", target_env = "gnu", not(miri)))]
use std::process::Command;

#[global_allocator]
static HEAP: heme_alloc::Heap = heme_alloc::Heap;

const CHILD: &str = "HEME_ALLOC_CHILD";
const MIB: usize = 1 << 20;

/// Whether a block of `size` bytes is a mapping of its own.
fn mapped(size: usize) -> bool {
    // SAFETY: `mallinfo2` has no preconditions.
    let count = || unsafe { libc::mallinfo2() }.hblks;
    let before = count();
    let block = std::hint::black_box(vec![1u8; size]);
    let after = count();
    drop(block);
    after > before
}

/// The answers for 1, 16 and 40 MiB.
fn answers(set: Option<(&str, &str)>) -> String {
    let mut c = Command::new(std::env::current_exe().unwrap());
    let name = "tune_glibc_mmap_keeps_blocks_up_to_32_mib_on_the_heap";
    c.args(["--exact", name, "--test-threads=1", "--nocapture"]);
    c.env_clear().env(CHILD, "1").envs(set);
    let out = String::from_utf8(c.output().unwrap().stdout).unwrap();
    let line = out.lines().find_map(|l| l.split_once("mapped: "));
    line.unwrap_or_else(|| panic!("{out}")).1.into()
}

#[test]
fn tune_glibc_mmap_keeps_blocks_up_to_32_mib_on_the_heap() {
    if std::env::var_os(CHILD).is_some() {
        println!("mapped: {:?}", [MIB, 16 * MIB, 40 * MIB].map(mapped));
        return;
    }
    let tuned = "[false, false, true]";
    assert_eq!(answers(None), tuned);
    assert_eq!(answers(Some(("MALLOC_ARENA_MAX", "2"))), tuned);
    // A choice of the user wins.
    for (name, value) in [
        ("MALLOC_MMAP_THRESHOLD_", "131072"),
        ("MALLOC_TRIM_THRESHOLD_", "131072"),
        ("GLIBC_TUNABLES", "glibc.malloc.mmap_threshold=131072"),
    ] {
        assert_eq!(answers(Some((name, value))), "[true, true, true]", "{name}");
    }
}
