# Compiler facts reader (experimental)

This opt-in Blood-side reader is a research tool for Blood-to-Rust translation.
It is not used by a normal Heme build, the regular `blood2rs` generator, or a
stock Blood compiler. It is not installed into or applied to the user's normal
Blood checkout.

## Why the compiler patch is kept

The normal blood2rs generator works from source syntax, names and local type
inference. Blood v0.0.28's public CLI can show source expansions and signatures
or produce lowered native/LLVM code, but it does not export the source-level
checked call and ownership information required by this experiment. Lowered IR
alone cannot reliably reconstruct which original expression was bound, its
instantiated argument/result and failure types, or the matching checked
ownership graph and its loan/release/drop decisions. This patch projects those
existing compiler results; it does not invent a second checker.

In hbench, five Rational call sites (including `Rational.parse(s)` and the
regression-threshold arithmetic) can be matched by UTF-8 source span, resolved
callee, types, failures and compiler-proved read/owner-drop facts at four local
inputs. The reviewed emitter can then preserve borrowing or consume only the
proven single-use owned values. This removed eight diagnostics and the one
legacy parse-line edit; the final patched Rust crate was byte-identical. It
does **not** make all Blood views Rust moves or replace the handwritten Rational
subset.

Keep this as a small patch against one exact Blood revision rather than a
long-lived fork: the stock compiler and query store remain untouched, upstream
changes can be reviewed at each Heme pin update, and ordinary builds need no
instrumented compiler. Related upstream ideas include the
[external backend IR](https://github.com/anomalyco/blood/issues/4787) and
[embedded tool/CLI entry](https://github.com/anomalyco/blood/issues/4842)
proposals; neither was confirmed to supply this exact source-level typed and
ownership-facts interface. Remove the patch when a supported upstream export
provides equivalent checked evidence and the pinned hbench generation,
opt-out equality and contradictory-facts refusal checks pass using that API
(or when the experiment is retired). Until then, an upstream pin change
requires deliberate review rather than automatic patch application.

## Prerequisites and isolated build

- Clean [anomalyco/blood](https://github.com/anomalyco/blood) checkout at
  [`c3b7430d145ebedb7248e0b92a86780d14c8c211`](https://github.com/anomalyco/blood/tree/c3b7430d145ebedb7248e0b92a86780d14c8c211).
- Official Blood v0.0.28 bootstrap compiler on `PATH`, a functioning local
  native compiler/linker (tested with clang 19.1.7 on Linux x86_64), Bash,
  Git, tar, and Python 3.12 (tested with 3.12.16). Heme’s
  [`scripts/build-blood.sh`](../../../build-blood.sh) can prepare a checksum-verified
  toolchain and checkout when `conformance/upstream.toml` still selects the exact
  Blood revision above (from the Heme repository root, use a fresh external
  directory, e.g. `scripts/build-blood.sh "$BLOOD_DIR" hbench`; then point
  `BLOOD` to `$BLOOD_DIR/src` and add `$BLOOD_DIR/toolchain` to `PATH`).
  The verified official release compiler, not the instrumented reader, is the
  bootstrap and deriver.
- Several GiB of free space and RAM. Use a writable, disposable local disk
  directory outside the Blood/Heme checkouts for scratch data and artifacts;
  large temporary caches on a RAM-backed filesystem should be avoided.
  Builds are intentionally single-job / single-threaded.

Use a disposable shell. From this directory, set `BLOOD` to the absolute path
of your pinned checkout.
Do not use a development checkout or an existing compiler store. For example:

```sh
BLOOD=/absolute/path/to/clean/blood
HERE="$PWD"
git -C "$BLOOD" rev-parse HEAD
git -C "$BLOOD" status --short
blood --version
clang --version
# The check below does NOT apply the patch.
git -C "$BLOOD" apply --check --whitespace=error "$HERE/compiler.patch"

# Set TMPDIR to a writable disk-backed location first if /tmp is RAM-backed.
WORK=$(mktemp -d "${TMPDIR:-/tmp}/heme-facts.XXXXXXXX")
mkdir "$WORK/tmp"
export TMPDIR="$WORK/tmp"
# Use the installed toolchain, without automatic toolchain setup.
export BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0
bash "$HERE/build-reader.sh" "$BLOOD" "$WORK/blood-facts"
python3 "$HERE/export.py" --blood "$BLOOD" \
    --exporter "$WORK/blood-facts" > "$WORK/facts.json"
```

`compiler.patch` adds a private analysis payload and
`blood.drive.facts_main` entry point. `build-reader.sh` uses `git archive` to
stage the pinned compiler and its required packages in a throwaway workspace,
initializes a fresh Git root there, applies the patch **only inside that
workspace**, and runs `blood load --stage-only` and
`blood build --dev blood.drive.facts_main`. The temporary build cache and
workspace are removed on normal script exit. Only the requested exporter
executable is retained. The stock compiler binary and source checkout remain
untouched.

`export.py` rejects an incorrect revision, modifications in the selected
input packages, and invalid source paths. It materializes the pinned `std`,
`pkg/binfmt`, `pkg/rational` and `apps/bbench` members into a separate
temporary checkout. The reader checks `apps/bbench/baseline.blood` by default
and its dependencies, with a fresh private database and no mounted
prebuilt standard-library receipts. The changed `.CheckedUnit` payload is
deliberately **not wire-compatible with upstream**. Never point the reader
at a normal Blood query database or mix its receipts with a stock compiler's.

## Validate the output

A successful invocation writes JSON to stdout (progress goes to stderr).
For the pinned baseline, the expected five direct Rational call sites are
`parse`, `mul_i64`, `gt`, `mul`, and `add_i64`. The prior verified run
also reported 57 calls across 11 body summaries. The command below validates
the pinned data, same-place drops, and input/executable/patch digests without
needing an existing store:

```sh
python3 "$HERE/verify.py" "$WORK/facts.json" "$BLOOD" --exporter "$WORK/blood-facts"
git -C "$BLOOD" status --short
```

For a historical report whose executable is no longer available, use
`--recorded-exporter-sha256 HASH` instead of `--exporter PATH`, taking HASH
from the independent evidence record. This checks the recorded identifier,
**not** the executable’s bytes. Always verify the actual executable for a
new generation run.

Continue with the [experimental emitter reproduction](emitter.md) to compare
historical Heme's generation with and without the verified compiler facts. The reader's JSON is **not** sufficient by itself to translate
every call; it is input evidence for an explicitly supported contract.

## Restore / clean up

No patch reversal, checkout reset, or recompilation of stock Blood is needed:
the reader's modifications were confined to its disposable source workspace.
Normal Heme/Blood use is unaffected. Confirm the original checkout remains
unchanged with `git -C "$BLOOD" status --short`. Keep the JSON and executable
only if you intend to use them for this exact pinned experiment. Otherwise,
remove the dedicated `WORK` directory created above after preserving any
results you want, and restore the shell's previous `TMPDIR`,
`BLOOD_TOOLCHAIN`, and `BLOOD_TOOLCHAIN_AUTO` settings (or close that shell).
Do not delete or replace your stock compiler or its cache.

## Verified scope

The previous Linux x86_64 run used the exact `compiler.patch` in this directory:
`68cb247061a5ef4e7c96d06360a7ee8f85a74ba13af8b2fa30449e4b49704569`
(SHA-256). The native reader was built and executed against the pinned
checkout. The resulting JSON identified all five target calls, nine inputs
and four matching local owner drops. Initial cold reader build was 488 s (about 4.74 GiB peak RSS);
the final incremental build was 103 s and the scoped extraction was 54 s
(previous host only). The staging step of the convenience build script
was separately checked to reproduce the exact compiled patched sources; a
second full cold build through that convenience script was not rerun.
See [reader-results.txt](reader-results.txt) for the recorded evidence.
No performance or byte-for-byte executable guarantee is made for other
machines.

## What the data means

* The query driver admits the checkout and invokes `QuerySession.inspect`
  on the selected source file and its dependencies, not a full workspace
  build. A refused check yields no consumable report.
* The reader joins `.Check/.TypedCore` and `.Access/.CheckedUnit` by definition,
  source expression ID and bound callee. Names and failure rows come from K2
  bindings and the callee's compiled `.Contract` signature. The original
  compiler type formatter renders the instantiated argument and result types.
* The added Access payload retains the ownership solver's complete
  `CheckedBody.facts` alongside the same solver output’s `CheckedBody.cfg`
  for concrete call bodies. Using the original graph’s op IDs after the
  solver has split edges or inserted operations would be unsound. It does
  not infer releases from spelling. `mode` is the Blood binder, not a Rust ownership
  decision. A `null` release denotes an operand without a use-site release.
  `changes` counts recorded changed paths; a missing summary is not proof
  of immutability. `transient` and `lent` report membership in the solver’s
  `transient_args` and `lent_args` sets.
* UTF-8 byte offsets are half-open and relative to the file. `op` and
  `place` are local to a single checked body. A separate body entry records
  loan kinds, lenders, holders, boundaries and owner drops. The wrapper
  records the upstream revision and the source, local adapter patch and
  executable hashes. These identify inputs, not a signed build attestation.
* This is a partial projection. No claims are made for generic templates,
  indirect calls, erased inline calls, lost or ambiguous source bindings,
  closures or trait dispatch. Missing evidence is not success. The Rust side
  must match its own reviewed contract, verify spans and reject unsafe
  consumption rather than assuming that every Blood view can be moved.


## Source attribution and license

The instrumentation patch modifies and contains context from the
[Blood compiler at the pinned revision](https://github.com/anomalyco/blood/tree/c3b7430d145ebedb7248e0b92a86780d14c8c211/compiler).
Blood is MIT-licensed, Copyright (c) 2026 Anomaly. Its exact
[upstream LICENSE](https://github.com/anomalyco/blood/blob/c3b7430d145ebedb7248e0b92a86780d14c8c211/LICENSE)
is preserved in [LICENSE-BLOOD.txt](LICENSE-BLOOD.txt).
Heme's own MIT license, Copyright (c) 2026 mkusaka, and its existing
third-party notices apply alongside that notice. This is an independent
local experiment, not a submission to or endorsement by Blood upstream.
