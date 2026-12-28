//! The limits of glibc with the allocator in place, as `heme-alloc-probe` finds them.
#![cfg(all(target_os = "linux", target_env = "gnu"))]
use std::process::Command;

/// Whether blocks of 1, 16 and 40 MiB are mappings of their own, and the page faults of vectors that
/// grow to 8 MiB.
fn probe(args: &[&str], set: &[(&str, &str)]) -> (String, u64) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_heme-alloc-probe"));
    c.args(args).env_clear().envs(set.iter().copied());
    let out = String::from_utf8(c.output().unwrap().stdout).unwrap();
    let field = |name| out.lines().find_map(|l| l.strip_prefix(name));
    let (mapped, faults) = (field("mapped "), field("faults "));
    println!("{args:?} {set:?}: {out}");
    (mapped.unwrap().into(), faults.unwrap().parse().unwrap())
}

const TUNED: &str = "[false, false, true]";

#[test]
fn tune_glibc_mmap_keeps_blocks_up_to_32_mib_on_the_heap() {
    assert_eq!(probe(&[], &[]).0, TUNED);
    assert_eq!(probe(&[], &[("MALLOC_ARENA_MAX", "2")]).0, TUNED);
}

#[test]
fn env_has_prefix_matches_glibc_malloc_threshold_overrides() {
    for (name, value) in [
        ("MALLOC_MMAP_THRESHOLD_", "131072"),
        ("MALLOC_TRIM_THRESHOLD_", "131072"),
        ("GLIBC_TUNABLES", "glibc.malloc.mmap_threshold=131072"),
    ] {
        assert_ne!(probe(&[], &[(name, value)]).0, TUNED, "{name}");
    }
}

/// `mallopt` is not safe once there are threads, so such a program keeps glibc's own limits.
#[test]
fn a_program_that_starts_a_thread_first_is_not_tuned() {
    assert_ne!(probe(&["thread-first"], &[]).0, TUNED);
}

/// A pool says so before it has any thread (`pool_state() != POOL_IDLE`), and its program keeps glibc's own limits, too.
#[test]
fn a_program_whose_pool_starts_first_is_not_tuned() {
    assert_ne!(probe(&["pool-first"], &[]).0, TUNED);
}

/// What the limits are for: freed pages are used again instead of being asked for anew.
#[test]
fn growing_vectors_fault_less_with_the_limits() {
    let tuned = probe(&[], &[]).1;
    // glibc's defaults, but fixed, as they are before the first large block is freed.
    let fixed = [("MALLOC_MMAP_THRESHOLD_", "131072")];
    let untuned = probe(&[], &fixed).1;
    assert!(
        tuned * 2 < untuned,
        "{tuned} page faults, {untuned} without"
    );
}
