# Compiler facts reader (experimental)

This page records the original compiler-facts experiment. Its patch and
measurements are retained as evidence; the original runner is no longer
part of the checkout. For supported source-reader setup, see the
[native conversion guide](../../native/README.md) and the
[four-scope guide](../../native/stage/DIRECT_CONVERSION.md).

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
See [reader-results.txt](reader-results.txt) for the recorded reader evidence
and [the emitter results](emitter.md) for the historical hbench comparison.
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
