//! Tests that a mistake stops the program: the test runs itself again as a child that makes the mistake.
use std::process::Command;

/// Runs each of `cases` in a child, which has to stop with `message`. `name` is the path of the test.
pub fn expect_traps(name: &str, message: &str, cases: &[&dyn Fn()]) {
    const CASE: &str = "HEME_ALLOC_TRAP";
    if let Ok(case) = std::env::var(CASE) {
        cases[case.parse::<usize>().unwrap()]();
        return;
    }
    for case in 0..cases.len() {
        let child = Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .env(CASE, case.to_string())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&child.stderr);
        assert!(
            !child.status.success() && said.contains(message),
            "case {case}: {said}"
        );
    }
}
