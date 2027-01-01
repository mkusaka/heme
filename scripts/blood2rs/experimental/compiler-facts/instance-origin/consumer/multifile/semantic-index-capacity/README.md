# Semantic index capacity hints (optional follow-up to streaming import)

Apply the one-file `semantic-index-capacity.patch` only to the exact seven
postimages of [the streaming importer](../streaming-facts-import/README.md).
The source manifest pins both full source maps and the patch hash. This is
an allocation strategy change, not a new conversion/lowering rule.

The actual input histogram for a large original manifest observed 403,444
semantic expression/call rows and 99,600 start-key buckets. Exactly 77,340
buckets had three rows; 194,774 actual argument lists contained one row.
The implementation reserves the exact observed nonempty argument-list
length for each of the existing ten vectors. It creates a new start-key
bucket with an initial capacity hint of three only on the proven missing-key
path; existing buckets append through the same stored index. No source
row, argument position, duplicate, optional count or proof field is removed.
Neither capacity is a maximum or a condition for semantic acceptance.

From a fresh isolated copy of the exact v1 source, verify all seven input
hashes, set PATCH to the absolute path of the incremental patch, run
`git apply --check "$PATCH"`, apply it and verify all seven postimages.
Build with the same pinned official Blood and independent fresh private
DB/cache/HOME/TMPDIR and use the
[existing real CLI regression driver](../streaming-facts-import/REGRESSION.md)
against two caller-pinned actual consumer builds. Normal Stage remains
unchanged.

## Actual measurements and regressions

Official stock Blood 0.0.28 typecheck accepted 437 definitions with zero
diagnostics; the native consumer built successfully. The v1 and v2b actual
source, compiler, inputs and environment were independently verified.

A single exact 50-root original scope pair at AS1536 MiB produced all four
ordinary successful audit/generation results and the same historical audit
and generated Rust bytes. Observed original rebuilt baseline vs v2b audit
was 3.009 -> 1.509 s and sampled peak RSS 141.93 -> 77.87 MB; generation
2.508 -> 2.009 s and 143.11 -> 79.40 MB. One pair is preliminary, not a
repeated general performance ratio.

The two large exact original inputs still exhausted the arena at AS1536
in both the original and this allocation candidate. At **the same AS2048
cap** one paired actual audit of each input (tuned v1 reference vs v2b)
completed ordinary exit 1 with no guard/signal. Both raw reports and full
JSON were byte/structurally identical to the prior independently checked
v1 reports:

| Original scope | v1 wall | v2b wall | v1 sampled peak RSS | v2b sampled peak RSS |
| --- | ---: | ---: | ---: | ---: |
| exec_hot_tc | 32.131 s | 23.709 s | 1644.58 MB | 1466.82 MB (-10.81%) |
| exec_tc | 29.164 s | 29.961 s | 1513.80 MB | 1348.47 MB (-10.92%) |

These are single paired observations. The second audit was slightly slower
despite lower sampled RSS; no universal speedup is claimed. Memory reduction
was observed in both complete same-cap runs. Sampled process-group peaks
are not exact max-RSS. MB is decimal. The source allocation model predicted
capacity savings; the actual RSS above is the measurement, not that model.

The separate portable regression driver ran all 15 synthetic controls plus
the unchanged original (32 real audits, 10 real generation invocations).
All exact results matched, including nine ordinary import refusals per
implementation and five generated 50-root outputs. Independent replay
checked the actual commands/output/guards and original bytes. These are
synthetic control inputs, not compiler evidence or new original roots.

A separate actual [two-job candidate CI run](https://github.com/mkusaka/heme/actions/runs/53185288025)
successfully rebuilt the pinned producer/consumer, verified the full
audit decision projection at AS2048 (excluding only freshly independently
checked producer ELF identities), regenerated the two prior clean original
structs with identical Rust SHA, and actually compiled both Rust libraries
with the exact official Rust 1.100.1 tree. Both CI AS1536 attempts were
actual arena refusals. No cross-runner speed comparison or addition to
the prior original coverage count is made. No generated program or
application/test runtime was executed.

[Actual path-neutral receipts and measurements](actual-metrics.json)
record the exact scopes, hashes, single-pair timings and capacity model.
The normal repository CI only tests this offline source recipe; the real
native and Rust comparisons above are separate observed runs.


The offline source-recipe tests are not a native compiler or parity test.
Run from this directory:

```sh
python3 -B -m unittest -v test_semantic_index_capacity_recipe
```
