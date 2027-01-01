# Bounded facts read-capacity hint (optional allocation follow-up)

Apply the one-file patch only to the exact seven postimages of
[the semantic index capacity experiment](../semantic-index-capacity/README.md).
Use the pinned source manifest and isolated stock-Blood build recipe. The
default native Stage and compiler producer are unchanged.

The pinned native standard-library whole-file reader bounds its initial
block-backed file-size allocation hint at 256 MiB; a filled byte buffer may
double. For the two actual large regular facts inputs the source model
therefore predicts a 536,870,914-byte capacity backing a much smaller actual
content length. The new private CLI helper uses the same official
SystemFs read-through-EOF API with a bounded regular-file hint
(`256 MiB < metadata length <= 512 MiB`, length plus one EOF probe byte).
It still validates the full actual bytes as UTF-8 and applies every original
report SHA and identity check. Metadata is never source identity or a read
limit. Stat failure, nonregular paths including symbolic links, small or
larger sizes use the exact original read_text path. If the file changes
between stat and read, the actual read continues through EOF, and the
existing hash gate still applies. Allocation timing/capacity may differ
for racing or sparse files; there is no universal resource guarantee.

From the fresh exact v2b source, verify all seven preimages, run
`git apply --check "$PATCH"` then `git apply "$PATCH"` with the absolute
path to this incremental patch, and verify all seven postimages. Rebuild
with the same pinned official Blood/Clang/LLVM/mold and fresh private
DB/cache/HOME/TMPDIR. Use the [actual CLI regression driver](../streaming-facts-import/REGRESSION.md)
and independently authenticated large manifests. Do not edit original
source, report bytes, or generated Rust.

## Actual measurements and regression

The official stock Blood 0.0.28 load, check and build all completed with
exit 0 and no guard. The candidate check had 438 definitions and zero
diagnostics. Both v2b and readhint source maps and ELF identities were
independently verified under the same local toolchain and environment.

The two authentic regular facts files are 353,786,497 and 325,088,474
bytes. For each exact original input, one actual v2b/readhint pair was
run at the **same AS1536 MiB** cap, alternating its execution order. The
v2b references both reported explicit arena exhaustion (rc101, no audit
report, no guard or signal). The readhint candidate completed both full
ordinary audits (rc1 because some original roots remain unsupported;
no guard/signal). Its full raw audit bytes and all JSON fields equal the
historical independently checked v1 and v2b reports at AS2048.

| Original scope | v2b at AS1536 | readhint at AS1536 | candidate sampled peak RSS | selected / audit-emitted / distinct diagnostics |
| --- | --- | --- | ---: | ---: |
| exec_hot_tc | arena rc101, no report (24.083 s) | full ordinary audit (25.698 s) | 1472.50 MB | 135 / 5 / 130 |
| exec_tc | arena rc101, no report (20.711 s) | full ordinary audit (27.171 s) | 1348.40 MB | 136 / 11 / 125 |

Thus the same 271-root full audit completes under a tested 25% lower
address-space cap (2048 to 1536 MiB). This is resource feasibility, **not**
a wall-time or RSS ratio against incomplete work. MB is decimal; sampled
process-group RSS is not exact maximum RSS or backing allocation capacity.
The modeled capacity reduction described above is not an observed allocator
capacity or a universal memory guarantee.

Both previously verified original struct roots (`bwasm.HtcRegsBuf`,
`bwasm.TcCodeBuf`) also passed clean singleton `--audit`, actual `--manifest`
at AS1536, and real pinned Rust 1.100.1 library compilation. Generated Rust
was byte-identical to the prior successfully generated artifacts; these
are the same two earlier original identities, not new unique coverage.

One actual >256 MiB facts hash authority test changed exactly one digest
nibble in a fresh small manifest, without copying or modifying the original
large facts. Both v2b and readhint returned exact ordinary exit 2, empty
stdout, no audit report and byte-equal expected hash-mismatch stderr.
The existing portable small-input regression ran all 15 synthetic controls
plus the unchanged original (32 real audits and 10 real generation calls).
All matched v2b and the earlier checked results; nine ordinary import
refusals per implementation and five positive generation pairs were
byte-identical. These synthetic controls are not new compiler evidence.
The large branch and small fallback are therefore exercised separately.

[Actual path-neutral measurements and independent evidence](actual-metrics.json)
record the exact scopes, receipts, outcomes and source-model boundary.
The earlier [v2b candidate CI](https://github.com/mkusaka/heme/actions/runs/53185288025)
real Rust proof remains separate; this readhint comparison is a local
same-environment actual run, not a new CI benchmark. No generated
application/test code was run, and no whole-app conversion or new fixed
coverage claim is made.

The offline recipe tests below do not execute the native converter or
establish its semantic parity.

```sh
python3 -B -m unittest -v test_facts_read_capacity_hint_recipe
```
