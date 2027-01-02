# Test report controls

`probe_tests.blood` is a Blood test file, not a `probe.main` program. Stage it as `src/probe_tests.blood` in a private test package with pinned `std`. Use the same explicit `--timeout 30` for both native and converted selections; retain the complete JSON reports and verify the source stays unchanged.

Select the five non-Skip cases by their fully qualified test names. Both engines must execute all five without cached verdicts or refusals: one pass and four intended failures. The failure details exercise a located Boolean check, a borrowed-text comparison (including raw tabs/newlines and an escaped backslash), signed operands, and negative zero. Equal exit statuses alone are not enough.

Select the Skip case separately. Native Blood stops with `Skipped` and the exact reason `intentional diagnostic fixture`. Until the converted report entry publishes a native skip record, the converted case must refuse before execution at `std.rt.test_skip`, not become a pass or an ordinary assertion failure.
