# Compiler-informed emitter experiment (hbench, Blood v0.0.28)

This is the archived compiler-facts proof of concept, intentionally not wired
into `gen.py`, the release updater, Cargo, or CI. The companion
[Blood-side reader](README.md) produces the report consumed by this experiment.
The existing generator is changed only inside an isolated historical Heme
candidate by applying `emitter.patch`. Nothing here changes the current port's
runtime, normal generation or default build.

## Historical inputs

The experiment targeted Blood v0.0.28 at
`c3b7430d145ebedb7248e0b92a86780d14c8c211` and Heme at
`9edbcad9bead40bde093dc797b506068af7b6e1f2cc4c9a1d179e71fc1f02153`.
The reviewed `emitter.patch` is retained as evidence. The historical
runner is available in Git history, not as a current generation path.

## Previous verification and limits

The retained `emitter.patch` was part of the final delivered PoC bundle
(archive SHA-256
`7626207505b8139a65208603927ee90f027129510a270371a88d2962c1dab108`).
The previously executed pinned reproduction, with the strict compiler reader,
had these results on Linux x86-64:

- 57 checked calls and 11 bodies were exported; the emitter used the five
  reviewed Rational call sites. The compiler provided resolved names, UTF-8
  spans, types, errors, access modes, transient/non-lent evidence and owner
  drop positions. A Blood view alone is not a Rust move.
- 8 generator diagnostics became 0; 21 unrelated standard-library signature
  warnings remained. Only the raw parse line changed, to `Rational::parse(&s)`.
  All 22 generator-owned Rust files matched the old patched checked-in crate
  byte for byte. All 27 files from the opt-out path matched ordinary generation.
  Contradictory input stopped generation; the legacy edit could not rescue it.
- 25 Python tests passed (9 parser, 9 updater, 7 new adapter). The exact
  regression threshold test's 34 cases and 15 separate reference CLI cases
  passed, as did the 135 live and 135 recorded conformance cases.
- The historical full Rust test run retained two failures on that restricted
  host: 73/74 library and 18/19 integration CLI tests. Both reproduced on
  unmodified historical Heme, and the observed telemetry and hook behavior
  matched the native Blood reference. Later test fixes are not part of this
  experiment's pinned baseline; neither full green tests nor new benchmark
  results are claimed here.

This proves a narrow compiler-informed adapter, not automatic translation of
Blood's general Rational library or arbitrary ownership. Rust's existing
handwritten positive finite decimal subset remains and its numeric domain
contract is not proved by the compiler facts. Generic and indirect calls,
FFI, arbitrary aliasing and mutation, other packages, and the release updater
are outside the experiment. Advancing the pinned revision requires review of
the source, ownership and adapter contracts. The experiment wrapper's
integration into the repository is separate from that prior measured run.
