# Test report controls

`probe_tests.blood` is a Blood test file, not a `probe.main` program. Stage it as `src/probe_tests.blood` in a private test package with pinned `std`. Use the same explicit `--timeout 30` for both native and converted selections; retain the complete JSON reports and verify the source stays unchanged.

Select the five non-Skip cases by their fully qualified test names. Both engines must execute all five without cached verdicts or refusals: one pass and four intended failures. The failure details exercise a located Boolean check, a borrowed-text comparison (including raw tabs/newlines and an escaped backslash), signed operands, and negative zero. Equal exit statuses alone are not enough.

Select the Skip case separately. Native Blood stops with `Skipped` and the exact reason `intentional diagnostic fixture`. Until the converted report entry publishes a native skip record, the converted case must refuse before execution at `std.rt.test_skip`, not become a pass or an ordinary assertion failure.

For a report compiler with Skip transport and positioned Skip lowering enabled, stage `skip_report_contract_tests.blood` as `src/skip_report_contract_tests.blood` and select the entire file. Require one pass, one skip, and two intended failures, with no cached or refused cases and exact native observations. A retained cohort child exercises the process boundary: dispatch slot 3 exits 77 with an invocation-relative ordinal of zero and the raw reason bytes. With no marker target or with an existing marker, the same slot exits 1 and prints the comparison; the existing file must not change. The ordinary text assertion has the same reason but must never be classified as Skip.

Stage `owned_failure/probe_tests.blood` separately as `src/probe_tests.blood`. Select the entire file and require both cases to execute without caching or refusal: a caught heap error that retains its full message, and an uncaught heap error that reports the checked error name and tag with no success marker. Compare full observations, not only the aggregate CLI exit code.
