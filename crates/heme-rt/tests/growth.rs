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
    let n = 400_000;
    let mut large = || {
        work(4 * n);
        let mut buffer = vec![1u8; 4 << 20];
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
