# Status

`-` not started / `~` partial / `x` done. Record the evidence for done (commands and results) in `docs/tools/<binary>.md`.
A finished implementation alone does not make Parity or Conformance `x`.

| Heme | Blood | Analysis | Implementation | Parity | Conformance | Benchmark | Release |
|---|---|---|---|---|---|---|---|
| hgrep | bgrep | x | x | ~ | ~ | ~ | - |
| hfd | bfd | x | x | ~ | ~ | ~ | - |
| hdu | bdu | x | x | ~ | ~ | ~ | - |
| hjq | bjq | x | x | ~ | ~ | ~ | - |
| hawk | bawk | x | x | ~ | ~ | ~ | - |
| hcsv | bcsv | x | x | ~ | ~ | ~ | - |
| hdiff | bdiff | x | x | ~ | ~ | ~ | - |
| hsort | bsort | x | x | ~ | ~ | ~ | - |
| htoml | btoml | x | x | ~ | ~ | ~ | - |
| hpm | bpm | x | x | ~ | ~ | ~ | - |
| hbat | bbat | x | ~ | ~ | ~ | ~ | - |
| hfzf | bfzf | x | x | ~ | ~ | ~ | - |
| hhash | bhash | x | x | ~ | ~ | ~ | - |
| hloc | blood-loc | x | x | ~ | ~ | ~ | - |
| hsd | blood-sd | x | x | ~ | ~ | ~ | - |
| hmd | bmd | x | x | ~ | ~ | ~ | - |
| hsed | bsed | x | x | ~ | ~ | ~ | - |
| hsqlite | bsqlite | x | ~ | ~ | ~ | ~ | - |
| hwc | bwc | x | x | ~ | ~ | ~ | - |
| hbench | bbench | x | x | ~ | ~ | ~ | - |

Every `~` and `-` is explained here:

- Blood v0.0.28 (`c3b7430d`): rebuilt all 20 reference binaries on macOS ARM64. All 9,836 cases passed both against the recorded results and in `heme-conformance --live` (no known divergences). Linux ARM64 passed all 9,836 recorded cases and 1,425 live `hgrep` cases after separating the OS-specific binary-file checks. The other Linux live comparisons and x86-64 verification remain outstanding. Earlier three-platform results are not evidence for the new version.
- macOS ARM64: `cargo nextest run --workspace --no-fail-fast` passed 9,103 tests in the staged update (5 skipped; nextest flagged 1 as leaky). Formatting, workspace Clippy with warnings denied, and `cargo shear` passed. `rt.py check` still differs from the checked-in runtime.
- [SQLite FTS5 batching](tools/hsqlite-engine.md#blood-v0028-update-partial): ported direct `INSERT SELECT` and normal-content `DELETE`. All 12 batch tests and 471 live cases passed. See the [30-run comparison](blood-28-performance.md#fts5-after-porting-the-batch-path) for the insert workload.
- [hbat](tools/hbat.md) implements a subset of the Git reader. The [SQL engine](tools/hsqlite.md) and [runtime](tools/heme-rt.md) still have upstream changes and tests to port.
- Benchmark: the [published results](../benchmarks/RESULTS.md) cover 93 workloads on macOS ARM64 at `6682277` against Blood v0.0.28. Linux CPU times and the [Grace comparison](blood-rust-grace.md) have not been updated from v0.0.25. The [local before-and-after comparison](blood-28-performance.md) is a separate experiment.
- Tests of the standard library: 1,989 of 5,654 matched in `heme-rt` and `heme-cli`. [The test map](tools/heme-rt.md) counts the others by reason.
- Release: none is planned. The tools are installed from source with `cargo install-git`. The release workflow exists but has never run.

The [release updater](../scripts/blood2rs/README.md#updating-a-release) stages a candidate outside the source tree. On macOS ARM64 at v0.0.28, `edits.py check` on the regenerated outputs reported zero differing lines in 40 packages after patches. This does not cover handwritten code, the SQLite engine or the runtime. `hbat`, `hbench` and `hgrep` still emit translator diagnostics; the updater leaves these packages for review.

How the code came from Blood:

- Translated by [`blood2rs`](../scripts/blood2rs/README.md): all 20 tools, and the crates that only they use. They run on `heme-rt`, which holds the parts of Blood's standard library that they use, most of it translated as well. In half of the packages a few lines are changed after the translation. Each page lists them under "Hand edits", with the reasons, and `scripts/blood2rs/edits` has them as patches.
- Converted mechanically from Blood's source and then corrected by hand: the SQL engine of hsqlite.
- Written by hand after Blood's design: `heme-alloc`, `heme-simd`, `heme-math`, `heme-blake3`, and the pool of threads in `heme-rt` (`pool.rs`, `tasks.rs`).
- The tag `before-conversion` keeps the last hand-written versions, some of which are faster than Blood in places.

Conformance means that every case matches Blood on macOS ARM64, Linux x86-64, and Linux ARM64, apart from the known divergences in `conformance/cases/`. Each tool's page has a port map and a test map, which list what was ported, replaced, or left out and why.
