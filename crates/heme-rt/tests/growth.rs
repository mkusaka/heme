//! `growth` compares work, and the pages that the system puts in place do not disturb it.
use heme_rt::steps::growth;
use std::hint::black_box;

fn work(n: u64) {
    black_box((0..n).fold(1, |x, i| black_box(x ^ i)));
}

/// The larger input needs 4 MiB on every run.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[test]
fn memory_of_the_larger_input_is_kept_from_run_to_run() {
    // Enough work that touching 1024 pages counts little: with a quarter of it, one machine for x86-64 measured 6.44.
    let n = 1_600_000;
    let mut large = || {
        work(4 * n);
        // One byte of each page: a page that is missing costs as much as ever, and writing takes next to no time. Filling the buffer
        // is work of its own: with it, this measured 8.4 to 8.7 on AMD EPYC 7763 and 9V74 in the build for x86-64-v3.
        let mut buffer = Vec::<u8>::with_capacity(4 << 20);
        for page in buffer.spare_capacity_mut().chunks_mut(4096) {
            page[0].write(1);
        }
        black_box(&mut buffer);
    };
    let times = growth(|| work(n), &mut large);
    let faults = || {
        let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
        // SAFETY: `usage` is a valid place for the answer, and zeroes are a valid value of it.
        let usage = unsafe {
            libc::getrusage(libc::RUSAGE_THREAD, usage.as_mut_ptr());
            usage.assume_init()
        };
        usage.ru_minflt
    };
    let before = faults();
    large();
    let new = faults() - before;
    // Memory that was given back would cost a fault for each of its 1024 pages.
    assert!(new < 32, "{new} page faults");
    println!("{times:.2}");
    // Four times the work. A busy machine once measured 2.42. Tests that use `growth` allow up to 6, so work that grows sixteenfold is
    // found as long as no more than half of it is missed: hence 2.
    assert!((2.0..6.0).contains(&times), "{times:.2}");
}

/// Planted: four times the input, sixteen times the work.
#[test]
fn quadratic_work_is_still_seen() {
    let quadratic = |n: u64| (0..n).for_each(|_| work(n));
    let times = growth(|| quadratic(500), || quadratic(2000));
    // More than the tests that use `growth` allow.
    assert!(times > 6.0, "{times:.2}");
}
