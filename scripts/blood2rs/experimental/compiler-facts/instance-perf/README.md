# Closed-instance reader performance experiment

**This is not the normal Blood-to-Rust converter.** The normal, verified four-scope
workflow is documented in [DIRECT_CONVERSION.md](../../../native/stage/DIRECT_CONVERSION.md).
This branch is a pinned performance and proof-export experiment. It performs a
static compiler query; it does not build or execute Switchblade, link host/FFI
code, or prove whole-program Rust equivalence. Do not install this reader into
a normal Blood toolchain or reuse a stock compiler query store with it.

## What was measured

- Switchblade v0.1.25: `2398cb866bc79787ecbebb255540b96c3591e1c4`.
- Blood v0.0.28 source:
  `c3b7430d145ebedb7248e0b92a86780d14c8c211`.
- Exact experimental Rev3 reader source patch SHA-256:
  `a8933808797b019c8b988001a6d598cb07211971eafce7746b135bbdb40fcb8c`.
  This is a separate export schema, not an upstream compatibility promise.
- The whole original workspace is staged and pinned. The selected root is
  `switchblade.main`; the five requested source files are
  `libs/switchblade_host/host.blood`, `libs/ui/host_abi.blood`,
  `src/host/app_services.blood`, `src/main.blood`,
  `src/search/index_walk.blood`. Link/instance analysis can traverse other
  dependencies; the exported proof is restricted to those selected files.
- Linux x86-64, 9 visible logical CPUs, approximately 9.7 GiB physical memory.
  Cold means a fresh isolated query DB and private copies of the **same**
  verified source and provider cache. It does not mean the kernel page cache
  was evicted. All profiled compared runs use a 4,608 MiB address-space cap, 750 s
  external time guard, the same profiler/helper and cache policy, and
  `BLOOD_QUERY_CACHE_MB` unset (pinned default 256 MiB).

| Producer / worker settings | Static query wall | Child CPU | Peak sampled group RSS | Outcome |
| --- | ---: | ---: | ---: | --- |
| Rev3 dev O0, J1 / threads1 | 683.871 s | 682.341 s | 1,766,027,264 B | rc0, no guard |
| Rev3 dev O0, J4 / threads4 | 323.111 s | 1,170.871 s | 1,963,892,736 B | rc0, no guard |
| Rev3 dev O2, J4 / threads4 | 130.958 s | 445.263 s | 1,954,033,664 B | rc0, no guard |

All three actual reports are **byte-identical** (15,340,993 bytes, SHA-256
`da5c20670f937156b143da131c9f516770478b1e1a804ec26211887e45376420`).
J4 reduces observed wall time by 52.75% (2.1165x), but uses 71.6% more child
CPU time. Rebuilding the **same reader source** with dev O2 while retaining
J4 reduces the same profiled query from 323.111 s to 130.958 s
(2.4673x, 59.47% shorter; CPU time 61.97% lower). Across the measured
J1 O0 and J4 O2 configurations this is 5.2221x (80.85% shorter).
This is not a claim of whole Rust conversion time. The previous 750.611 s
guard-terminated invocation had no output and is not an infinite hang or a
successful timing baseline.

### Recommended operational settings (no profiler)

The final portable branch runner was also executed with the same optimized
reader and fresh identical projection/cache, **without** a profiler:

| Optimized reader workers | Static query wall | Child CPU | Peak sampled group RSS | Outcome |
| --- | ---: | ---: | ---: | --- |
| J1 / threads1 | 218.142 s | 217.145 s | 1,734,565,888 B | rc0, no guard |
| J4 / threads4 | 149.362 s | 538.178 s | 1,947,545,600 B | rc0, no guard |

Both complete reports have the identical 15,340,993-byte raw SHA above.
J4 is the faster observed wall-clock setting (1.4605x, 31.53% shorter)
for this host and target. J1 is preferable under CPU budget or memory
pressure: approximately 59.65% less child CPU and 10.94% less sampled
group RSS here. Both used the same address-space/resource caps; sampled
RSS is not a guarantee of a smaller safe limit on another host. Leave
the cache cap at its pinned default. The profiled and unprofiled runs
are separate single observations, not an estimate of profiler overhead.

The old independent structural gate rejected each complete report on
projected places without parents. The separate source-backed validator in
this directory was run on the same retained raw bytes: it checks the exact
official materialized detached suffix representation and packed CFG/Facts
tables, does not invent parent IDs, and does not relax the existing ordinary
checks. Independent revalidations of the completed reports accepted the same 234 selected
source definitions and 78 reported products: 35 checked proofs, 43
explicitly unavailable. Eight checked graphs contain 229 detached paths
and 229 matching places; 156 actual drop references were checked. The old
refusal is retained; revalidation is not a second compiler invocation.

**Remaining blockers:** All 43 unavailable rows have an actual
`.CheckedUnit` hash (39 plain requests, 4 specialized); the entry itself is
unavailable. Independent exact-edge correlation finds the entry plus 25
other products referenced by 42 exported call edges. The other 17 have no
visible incoming edge from the available callers, which does not establish
they are unused. Rev3 coalesces export-condition failures rather than
projecting per-product reasons. Plain Value/Concrete and other excluded
product paths need actual origin/ownership evidence, not invented proof.
There are also unaddressed normal-report visibility observations (133
explicit private Plugin declarations projected as nonprivate). The
performance comparison preserves this known evidence problem; do not use
this experiment as a replacement for the independently verified reader.

## Profiler

The pinned official compiler exposes `blood profile --bin PATH --sample
--sampler sigprof -- ARGS...`; `blood profile --help` also shows
`--alloc`, `--prove`, and self-profile options. The SIGPROF helper is
built from the exact official source with `blood-dev build-prof`. It was
not bundled in this release's local installation:

```sh
CC=/abs/clang /abs/blood-dev build-prof --repo /abs/clean/blood --out-dir /abs/new-prof-dir
PROF_DIR=/abs/new-prof-dir /abs/blood --json profile --bin /usr/bin/python3 \
  --sample --sampler sigprof --runs 1 --warmup 0 -- -c 'sum(i*i for i in range(15000000))'
```

On this Linux host the stock SIGPROF self-time probe actually emitted 694
mapped samples. Kernel perf software task-clock counting worked, but
`perf record` captured zero samples; hardware cycles and ptrace were not
available. Gprofng collected some named samples but emitted a timer warning
and poor coverage. Do not rely on an empty or partial sampler as proof
of a hotspot. The `--prove` profile mode is a BIR proof census, not a CPU
sampler.

For bounded measurements we used a small **diagnostic-only** addition to
the official SIGPROF helper: an mmap-backed raw PC snapshot retains already
captured samples after a time guard. It samples only the explicitly
launched reader. With a successfully opened fresh raw snapshot it clears
its own preload environment so that unrelated child programs do not
inherit it; invalid or absent snapshots are not accepted as profiling
evidence. The stock normal exit text report remains present. Build from the pinned source without modifying it:

```sh
bash build-live-profiler.sh /abs/clean/blood /abs/clang /abs/new-live-helper
```

The helper source reconstruction and actual helper build were checked
byte-for-byte with Clang 19.1.7 here (ELF SHA-256
`07a06d1be9cd6e71611d194e9d11edbd38a15bac37c762cf73d51028e873a60d`).
The raw decoder takes a snapshot file and the exact reader ELF:
`python3 summarize_raw.py /abs/profile.pcs /abs/reader`. Samples are
instruction-pointer self-time observations, not stack or wall-time
percentages. The J1 run had 46,020 nonzero samples, 42,246 resolved in the
main ELF, zero drops (approximately 460.2 sampled CPU s out of 682.34 s).
Top all-sample shares: BLAKE3 `mix_cv_x4` 11.0%, `ctrl_load16` 4.16%,
`mix_block_x8` 3.54%, `mix_block_x4` 1.51%, ownership
`flow_close_parents_from` 0.46%. J4 had 54,448 samples, 49,953 main ELF
resolved, zero drops (approximate coverage 46.5%). Signal sampling under
concurrency has lower coverage. The O2 J4 capture had 20,152 samples,
17,563 resolved in the main ELF and zero drops (approximately 45.3% CPU
coverage), with `mix_cv_x4` at 1.47% of all samples. O2 also changes
inlining and symbol attribution, so these sample shares do not measure
a direct function-level speedup. Hashing/allocator/query/ownership work
is distributed, not a single observed lock or I/O stall.

## Reconstruct the compiler source

Use trusted local, checksum-verified official tools. Keep the stock Blood
checkout and Heme/Switchblade checkouts unchanged. The exact source replay
has 3,223 regular files and the retained manifest is
`7e09b6e7d4143d23e55c08c533248a125e1d0e198a3bff5c9b23651a404bcb27`
(SHA-256). It deliberately constructs a reduced workspace with only
compiler, std, core/binfmt/diff/verify; the patch is applied there, not to
the original checkout. Python is used here for reproducible **experimental
measurement preparation and proof validation**, not the normal native
conversion entry point.

```sh
HERE=$(pwd -P) # this directory
WORK=/abs/local/external-scratch
python3 -B "$HERE/prepare-rev3-source.py" \
  --blood-checkout /abs/clean/blood --out "$WORK/rev3-source" \
  --patch "$HERE/compiler-v24-instance-rev3.patch" \
  --manifest "$HERE/rev3-source-manifest.json"
```

The previous successful baseline was compiled with the official pinned
Blood compiler (SHA-256
`988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10`)
using `build --dev --offline --db /abs/private-db
blood.drive.facts_main -o /abs/reader`. Its actual LLVM trace records 294
O0 tiles. The measured O0 binary SHA-256 is
`c8aa01bd5c0c06a69afcc3441a1220a7d1e31c2f7b7d61d251b01cbfeb85a58a`.
The exact ELF hash is an observed identity, not a guarantee of
cross-host byte-reproducible linking.

### Same-source optimized dev build

The optimized experiment changes the reader's own code generation, not the
analyzed application's source or semantic check policy. It uses the
official Blood bootstrap in **dev** mode with explicit
`--opt 2 --lto off --pgo off --offline`, the LLVM backend, and no
added symbols/build-ID flag. A fresh source checkout/database/cache/HOME
is required. Do not use `--release` or disable verification to make the
measurement pass.

The following script records separate plan, prepare, stage-only load,
official type/Access check, and build evidence. The measured build used
the same compiler commands and source/tool pins; the published wrapper
also adds fail-closed path/nonregular-input, signal and guarded-exit checks
for reproducible use. It pins the exact official
Linux x86-64 bootstrap, Clang 19.1.7 driver, and libLLVM 19.1 shared library
bytes used in this experiment. All other configurations must be evaluated
and pinned separately, not substituted into these measurements. Set a
working linker/compiler library environment for that explicit toolchain.
The [observed toolchain package pins](toolchain-linux-x64.json) list the
verified official Blood release archive, the eight Debian amd64 archive
hashes (Clang/LLVM `1:19.1.7-3+b1`, mold available
`2.37.1+dfsg-1`), and actual loaded tool file hashes. Obtain those exact
archives from their trusted release/package sources and verify them
before extracting into a private sysroot; do not silently use a different
package when an archive is unavailable. For that sysroot on this host the
working environment was its `usr/lib/llvm-19/bin` and `usr/bin` on PATH,
and `usr/lib/x86_64-linux-gnu` plus `usr/lib/llvm-19/lib` on
LD_LIBRARY_PATH. Set CC and B2R_LLVM to their real regular files. The
presence of mold does not prove the build selected it.
Each phase has fresh output files and a bounded process group; the script
checks memory/free disk at phase start and during the phase.

```sh
# Use the reconstructed source from above. Do not reuse a previous candidate output.
export B2R_BASE="$WORK/rev3-source"
export B2R_MANIFEST="$HERE/rev3-source-manifest.json"
export B2R_PATCH="$HERE/compiler-v24-instance-rev3.patch"
export B2R_OUT="$WORK/rev3-o2"
export B2R_STOCK_BLOOD=/abs/official/blood
export B2R_LLVM=/abs/libLLVM.so.19.1
export CC=/abs/clang
unset PYTHONOPTIMIZE
bash "$HERE/run-rev3-o2-selfbuild.sh" plan
# After confirming sufficient resources (at least 8 GiB available RAM and
# 8 GiB free disk), explicitly opt into the isolated build.
export B2R_APPROVED_BUILD=exact-rev3-o2-perf
for phase in prepare load check build; do
  bash "$HERE/run-rev3-o2-selfbuild.sh" "$phase" || exit $?
done
```

The staged source is given its own empty local Git root (no remotes or
commits) so that Blood's cache-outside-checkout rule still holds on a host
with an enclosing working tree. An initial attempt without this boundary
was correctly refused before the check; it was not retried in-place.
The isolated corrected build's source manifest is identical. Never
override the official cache boundary check.

Actual same-source optimized build: stage-only load 38.619 s, official
type/Access check 180.596 s (zero diagnostics), and dev O2 build 1,271.174 s,
all exit 0 with no resource guard. The observed build peak sampled compiler
RSS was 5,076,008,960 B. The LLVM trace reported 294 tiles and 767.341 s
LLVM wall time: 273 O2, 16 O1, 4 O0, and 1 cold tile. The new unstripped
Linux x86-64 ELF is 33,152,144 B, SHA-256
`3f7cf2b1a0c8630fd3c5eb25add9007863cd2643d5c2a5524fccb666f4967a86`.
All 3,223 compiler source files and explicitly pinned tool bytes were
reverified unchanged after the build. Do not compare the build duration
against an O0 build on a different host as an optimization speedup.
The first actual independent tiny closed-instance gate passed with
byte-identical output SHA-256
`33d371eeb93be38ac96d7802682a78d8b7205e1e05e9c93f4011dee4abd825d6`,
preserving one checked and one unavailable instance across eight selected
source definitions. This smoke test is correctness evidence, not a
whole-program speed comparison.

The optimized reader also passed the independent actual normal-export
regression on **25 selected source files (50 ordered facts/syntax
records)**. All raw bytes matched the prior actual Rev3 O0 captures:

| Normal export scope | Files | Exact raw SHA-256 |
| --- | ---: | --- |
| Upstream fixture | 2 | `473f64a9ec1d75818102ba42f4e8be14f64a15bff8545717946395351a6ed09d` |
| Spring | 5 | `66778d696867e981d0cb4e8bb5c55f4bc85739999cb2418a8096bd5ac083b60d` |
| Matcher | 3 | `a3aca3571fa1e11d5548f7cdbd0f8e2590e82b62c052d22336c6d1f7fa5cc5f8` |
| Authority | 4 | `f4d136211da3d2daaf481bf5115e3c1abc1de3b64fb0eb2f477aa07bf7e610e5` |
| Plugin | 11 | `e5f3206b23234690762153ef4f5c9a7454038bd7d2ced01a41efe3c00e294da0` |

Each fresh actual batch exited 0 without a guard. The independent exact
data gate also preserved all 15 legacy tables and syntax for the 24 files
with an available v23 predecessor; the small only-open fixture had no old
v23 capture. The Authority/Plugin original strict detached-observation
refusals and their separate narrow revalidations remain distinct. This
is same-source correctness regression, not new Rust test coverage,
whole-program semantic readiness or a performance comparison with an
archived machine.

## Prepare and measure the pinned original target

First use the existing main-branch
[complete original workspace check](../../../native/stage/README.md#complete-original-workspace-check-only)
with the pinned Switchblade checkout, the official Blood checkout and
bootstrap, and the exact trusted Linux x64 native archive slot from the
committed lock/provider manifest. That gate checks 16 packages / 20,576
definitions and the complete 1,586 original regular-file bytes; it does
not run the app.

Let `STAGE_OUT` be that **actual successful** native stage output with
`receipt.json`, `pinned/`, `pkgs/` and the raw frozen check/fetch receipts.
Use the reviewed exact receipt digest, not an arbitrary supplied result.
The projection command independently checks the original stage, locked
provider/cache bytes and the pinned 681 std Blood files. It creates
an external private copy containing the original bytes plus the
explicit std member (2,267 source files), without altering the original
source or lock. The exact historical projected source digest is
`913dcb55782987d8e1cbff91fbcaffc08ad74278b19132eeb3770b427a60128e`.
Authoritative package/slot files are verified from the pinned provider.
Regenerated Git transport packs or image-keyed derived cache files may
differ from historical transport bytes. For any comparison use the
**same** prepared projection and cache manifest for both invocations.

```sh
BLOOD_SRC=/abs/clean/blood
GIT=/abs/git
GIT_SHA=$(sha256sum "$GIT" | cut -d' ' -f1)
STAGE_SHA=$(sha256sum "$STAGE_OUT/receipt.json" | cut -d' ' -f1)
PROJECTION="$WORK/instance-projection"
python3 -B "$HERE/prepare_instance_projection.py" \
  --checked-stage "$STAGE_OUT" --stage-receipt-sha "$STAGE_SHA" \
  --package-cache "$STAGE_OUT/pkgs" --blood-source "$BLOOD_SRC" \
  --git "$GIT" --git-sha "$GIT_SHA" --out "$PROJECTION"
PROJECTION_SHA=$(sha256sum "$PROJECTION/projection.json" | cut -d' ' -f1)
```

The bounded runner accepts an explicitly reviewed reader ELF digest,
patch digest, complete projection/cache hashes and the original
independent validators. It records exact argv, allowlisted offline
environment, CPU/wall/peak sampled group RSS and raw stdout/stderr with
hashes, preserves external timeout/memory/disk guard reasons, and
rehashes source/cache/tool identities. It launches the **reader**, not
Switchblade.

```sh
READER="$B2R_OUT/blood-facts-v24-instance-o2" # or the reviewed O0 baseline
# Verify this digest against the actual isolated build evidence.
READER_SHA=$(sha256sum "$READER" | cut -d' ' -f1)
PATCH="$HERE/compiler-v24-instance-rev3.patch"
PATCH_SHA=a8933808797b019c8b988001a6d598cb07211971eafce7746b135bbdb40fcb8c
RUN="$WORK/instance-run-j4"
python3 -B "$HERE/profile_static_instance.py" \
  --workspace "$PROJECTION/pinned" --package-cache "$PROJECTION/pkgs" \
  --manifest "$PROJECTION/projection.json" --manifest-sha "$PROJECTION_SHA" \
  --blood-source "$BLOOD_SRC" --git "$GIT" --git-sha "$GIT_SHA" \
  --validators "$HERE" \
  --instance-validator-sha fb667a2dd1ec2f00e9114aa5f43f477bf94ba9a9a3450c144ba8fa6f3c73fd45 \
  --place-validator-sha 64c9c099312748847e363a3e1144a93bb39112a715102159288d4cb7b07ddf77 \
  --target full-entry --reader "$READER" --reader-sha "$READER_SHA" \
  --patch "$PATCH" --patch-sha "$PATCH_SHA" --out "$RUN" \
  --jobs 4 --threads 4 --timeout 750 --as-mib 4608 \
  --ram-floor-mib 4096 --disk-floor-mib 5120
```

Omit `--query-cache-mb` for the pinned default 256 MiB policy. Repeat in a
**new output directory** with `--jobs 1 --threads 1` for the baseline
worker comparison. To sample both comparable runs, add
`--profile-helper /abs/new-live-helper/libprof-live.so --profile-helper-sha
<verified-sha256>` to the same command, with the exact same helper and
sample period. The runner preloads the helper into the selected child
only and records/validates the raw snapshot. Profile samples, especially
under parallel signals, are not complete CPU traces.

The historical validator can return a nonzero **wrapper** status on a
completed report. Inspect `cold/result.json`: a guard, compiler nonzero
exit or immutable input drift is not a valid result. Do **not** suppress
these checks. The following separate revalidator uses the exact reviewed
reader, patch and patched compiler source and the full staged source map.
It accepts only the source-backed detached representation with the
independent packed CFG/Facts cross-checks; the original strict refusal
remains unchanged. An accepted revalidation may still contain unavailable
instances.

```sh
python3 -B "$HERE/revalidate_instance_receipt.py" \
  --run "$RUN" --compiler-source "$B2R_BASE" \
  --reader "$READER" --reader-sha "$READER_SHA" \
  --patch "$PATCH" --patch-sha "$PATCH_SHA" --gate "$HERE" \
  --out "$WORK/instance-run-j4-revalidation.json"
```

For an exact matched pair (fresh independent runs, accepted separate
revalidation receipts and identical raw output), use:

```sh
python3 -B "$HERE/compare_perf_runs_revalidated.py" \
  --base "$BASE_RUN" --candidate "$CANDIDATE_RUN" \
  --base-revalidation "$BASE_PROOF" --candidate-revalidation "$CANDIDATE_PROOF" \
  --gate "$HERE" --revalidator "$HERE/revalidate_instance_receipt.py"
```

Use `--allow-producer-diff` **only** for explicitly reviewed same-source
producer builds (e.g. O0 versus O2), still requiring exact same patch,
source/cache, other runtime configuration and accepted byte-identical
reports. Never compare a guarded/censored run as a full completion speedup.
The published repository contains source patches, scripts and aggregate
measurements, not private raw reports, executable images, query databases
or provider caches.

### Local source and synthetic checks

```sh
for f in ./*.sh; do bash -n "$f"; done
python3 -B test_compare_perf_runs.py
python3 -B test_build_guard.py
python3 -B test_portable_perf.py
```

These are synthetic source/guard controls (including incomplete profile
refusal and guard/interrupt child exit 0), not another full compiler query.
The optional `test_detached_gate_actual.py --help` and
`test_revalidation_receipt_actual.py --help` accept explicit private
actual report/receipt paths for the separate actual-based negative tests. Actual profile, full-report parity and the strict independent
data gate are separate evidence. The branch-only CI workflow exercises the lightweight source and
synthetic checks (12 comparison controls, 3 build guard/interrupt controls,
24 portable-runner controls, and the existing 9 offline updater tests).
It does not fetch or build a third-party application. The separate actual
negative ownership/receipt gates rejected 23 and 8 controlled mutations
respectively.
