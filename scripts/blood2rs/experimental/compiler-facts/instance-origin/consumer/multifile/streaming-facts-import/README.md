# Streaming native facts import (optional v8 experiment)

Apply this **three-file consumer patch only to the exact accepted v7-r5b
source** from [the preceding experiment](../transient-fallible-view/README.md).
The [source manifest](source-manifest.json) pins all seven input and output
files. This is an opt-in native consumer experiment, not a change to the
default Stage, the compiler facts producer, the original application, or
the Heme runtime. It introduces no new ownership or conversion authority.

## Motivation

The original frozen-input experiment observed normal arena exhaustion on
two large original facts reports under both 1536 MiB and 2048 MiB address
space limits. The independent official Blood sampling profiler localized
the trap to generic JSON object/list construction in
`std.json.decode<Value>`, before the native semantic index could be built.
The two dominant tables, `expressions` and `calls`, represented about 83%
of the actual input bytes. The patch does not increase a limit or remove
an identity or proof check.

## Implementation

- Borrow fields through the pinned `Value.get_view` (the same
  last-duplicate-key semantics as `Value.get`); retain owned strings where
  the semantic index needs them.
- Hash the existing UTF-8 byte view rather than constructing another full
  byte vector.
- Use a bounded RFC 8259 Cursor for the two large top-level tables and run
  each row through the same Value decoder and semantic row checks. Preserve
  all other parsed fields, duplicate-key ordering, and the original JSON
  versus semantic-identity refusal distinction. The shadowed values are
  also decoded; invalid JSON is not hidden by an earlier semantic refusal.
- Replace the detached-place source-use search with equivalent exact
  checked graph-key/place membership and invalid-argument evidence.
  Existing typed/checked graph, path, loan and drop checks remain.

## Reproduction

Reconstruct v7-r5b with the preceding exact recipe. In a **fresh isolated**
copy of the seven source files, verify every preimage against
`source-manifest.json`. Set `PATCH` to the absolute path of `streaming-facts-import.patch`. From that
fresh consumer source directory run `git apply --check "$PATCH"`, apply it
with `git apply "$PATCH"`, and verify every postimage. Build both copies with the
same official pinned Blood/Clang/LLVM/mold and identical offline, fresh
DB/cache/HOME/TMPDIR and resource guards. The measurements below use the
actual native `--audit` and `--manifest` entrypoints; never execute the
application or generated program as part of import benchmarking.

## Actual same-environment measurements

The exact baseline and candidate built with the official pinned Blood 0.0.28
compiler, identical private source/toolchain environment and fresh per-variant
cache. Independent verification checked the seven source files, actual check
and build receipts, and ELF hashes. The locally rebuilt baseline executable
is not byte-identical to the historical executable; its original 50-root
audit and generated Rust were verified byte-identical to that prior result.
Both versions freshly compiled the unchanged generated Rust as a library with
Rust 1.100.1 (two successful actual compiler invocations, not 100 new roots).

Three alternating real comparisons of one exact 50-root original scope at
the same 1536 MiB address-space cap:

| Operation | Baseline median | Candidate median | Wall speedup | Sampled peak RSS |
| --- | ---: | ---: | ---: | ---: |
| Native audit | 4.011 s | 2.009 s | 1.997x | 141.7 -> 82.8 MB (-41.6%) |
| Native generation | 3.564 s | 2.028 s | 1.757x | 143.3 -> 83.5 MB (-41.8%) |

Every paired audit and generated Rust output was byte-identical to the
previous actual output. RSS is a sampled process-group maximum, not an
exact process max-RSS measurement. Reported MB is decimal. These observations
are one scope and a small sample size; they are not universal performance
claims or a benchmark of the generated program.

For the two much larger original single-file manifests, both consumers
still exhausted the arena under the 1536 MiB cap. In exec_hot_tc, the
candidate progressed past former whole-document DOM construction to
row hydration; exec_tc also changed its observed allocation trap site. At
the **same 2048 MiB cap**, both baseline runs still trapped (exit 101,
no audit); both candidate runs completed ordinary audits (exit 1 with
a report and no resource guard or signal):

| Original scope | Baseline sampled peak RSS | Candidate sampled peak RSS | Exact audit roots | Audit-positive | Distinct own diagnostic roots |
| --- | ---: | ---: | ---: | ---: | ---: |
| exec_hot_tc | 1902.9 MB | 1645.7 MB | 135 | 5 | 130 |
| exec_tc | 1867.6 MB | 1514.2 MB | 136 | 11 | 125 |

The 271 selected original rows have independently validated source identity
and scope membership. The baseline produced no report, so no same-output
parity or completed-speed ratio is inferred for these inputs. Of the
16 audit-positive roots, two original structs (HtcRegsBuf and TcCodeBuf)
were actually isolated, cleanly audited in the same full manifests,
generated without edits, and compiled to real Rust libraries. Grouped
dependency-context refusals remain scoped refusals, not individual
unsupported declarations. There is no application execution or test-runtime
claim, and the actual semantic blockers are not addressed by this
performance patch.

## Regression

See the [portable actual CLI regression driver](REGRESSION.md). Its nine
offline Python unit tests exercise source/digest and synthetic input
construction only. The executable comparison additionally passed all
15 deterministic synthetic JSON mutations plus the unchanged original
actual input, with 32 real audits and ten real generation invocations at
the identical 1536 MiB cap. Nine import-refusal cases returned the precise
same ordinary exit 2 on each implementation; the unchanged original and
four shadow controls generated fully byte-identical 50-root Rust. These
synthetic cases are not additional compiler facts or original declarations.

The [path-neutral actual measurements and receipt pins](actual-metrics.json)
record these exact observations. Raw compiler exports, original application
sources, executable files, and local paths are not included here. Normal
repository CI adds only the offline recipe and regression-driver unit checks;
the native runtime comparisons remain explicitly separate actual runs.

Run all offline controls:
```sh
python3 -B -m unittest discover -s . -p 'test_*.py'
```

