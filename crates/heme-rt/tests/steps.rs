//! `check` measures again after too many steps, and only then.
#![cfg(target_os = "macos")]
use heme_rt::steps::StepBudget;
use heme_rt::testing::check;
use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// A virtual Mac has no count of instructions, and then there is no limit to go over.
fn counts_here() -> bool {
    let counted = heme_rt::steps::counted();
    if !counted {
        eprintln!("this system does not count instructions");
    }
    counted
}
fn work(n: u64) -> u64 {
    (0..n).fold(1, |x, i| black_box(x ^ i))
}
/// How often `check` ran the body, and the text of its failure.
fn runs(mut body: impl FnMut(usize)) -> (usize, Option<String>) {
    let mut n = 0;
    let failed = catch_unwind(AssertUnwindSafe(|| {
        check(|| {
            n += 1;
            body(n);
            Ok(())
        })
    }));
    let text = failed.err().map(|cause| {
        let known = cause.downcast_ref::<String>().cloned();
        known.unwrap_or_else(|| cause.downcast_ref::<&str>().unwrap_or(&"?").to_string())
    });
    (n, text)
}

/// Planted: the work is a hundred times what the limit allows.
#[test]
fn work_that_is_always_too_much_fails_after_five_measurements() {
    if !counts_here() {
        return;
    }
    let (n, text) = runs(|_| {
        let _steps = StepBudget::new(10_000);
        work(1_000_000);
    });
    assert_eq!(n, 5);
    let text = text.expect("it has to fail");
    assert!(
        text.starts_with("over the limit of 10000 instructions each time: ["),
        "{text}"
    );
    assert_eq!(text.matches(',').count(), 4, "five counts: {text}");
}

#[test]
fn one_disturbed_measurement_does_not_fail_the_test() {
    if !counts_here() {
        return;
    }
    let (n, text) = runs(|n| {
        let _steps = StepBudget::new(200_000);
        work(if n == 1 { 1_000_000 } else { 100 });
    });
    assert_eq!((n, text), (2, None));
}

#[test]
fn every_other_failure_counts_at_once() {
    let (n, text) = runs(|_| assert_eq!(1 + black_box(1), 3, "a wrong value"));
    assert_eq!(n, 1);
    assert!(text.unwrap().contains("a wrong value"));
    let mut n = 0;
    let failed = catch_unwind(AssertUnwindSafe(|| {
        check(|| {
            n += 1;
            Err("an error".into())
        })
    }));
    assert!(failed.is_err() && n == 1);
}

/// A wrong value is not hidden by a limit that was passed before it.
#[test]
fn a_wrong_value_in_the_second_measurement_fails() {
    if !counts_here() {
        return;
    }
    let (n, text) = runs(|n| {
        {
            let _steps = StepBudget::new(200_000);
            work(if n == 1 { 1_000_000 } else { 100 });
        }
        assert!(n == 1, "a wrong value");
    });
    assert_eq!(n, 2);
    assert_eq!(text.as_deref(), Some("a wrong value"));
}

/// What the body makes itself is new each time: the seeds begin at 0 again, and lists and tapes are as at first.
#[test]
fn every_measurement_starts_from_the_same_state() {
    if !counts_here() {
        return;
    }
    let mut seen = Vec::new();
    let (n, _) = runs(|_| {
        let mut one = Vec::new();
        for seed in 0..8 {
            let (words, mut tape) = heme_rt::testing::case_words(seed, &[256, 1000, u64::MAX]);
            one.push((seed, words, tape.pick_any()));
        }
        seen.push(one);
        let _steps = StepBudget::new(10_000);
        work(1_000_000);
    });
    assert_eq!(n, 5);
    assert_eq!(seen.len(), 5);
    assert!(seen.iter().all(|one| *one == seen[0]));
}
