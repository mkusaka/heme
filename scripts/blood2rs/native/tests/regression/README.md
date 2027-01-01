# Native converter regression

Build the current `native/*.blood` converter with official Blood 0.0.28.
Then run with absolute paths, a **new** output directory, the pinned Blood
and Switchblade Git repositories, and Rust 1.100.1:

```sh
scripts/blood2rs/native/tests/regression/run.sh \
  "$OUT" "$BLOOD" "$BLOOD_SOURCE" "$SWITCHBLADE_SOURCE" "$NATIVE" "$RUSTC"
```

The shell bootstraps private workspaces and binaries. The assertions run in
Blood. No Python or checked-in executable is needed.

- **Refusals:** all 34 inputs from the [historical controls](../../../experimental/compiler-facts/instance-origin/consumer/multifile/legacy-refusal-controls/README.md).
  The CLI constant and authored transient view must generate Rust with clean
  facts. Clean `parse_cli` must get beyond both mutation sites; a later
  diagnostic is allowed. Mutations must produce ordinary refusals with the
  expected diagnostic or source site. The same v5 inputs must demonstrate
  nine false acceptances on a rebuilt historical v5.
- **Smoke:** `arithmetic` covers checked arithmetic and range loops;
  `branches` covers enum payloads and matching; `equality` covers owned
  and borrowed structural comparisons and a refusal for custom equality.
  Run original Blood and unmodified compiled Rust, comparing stdout exactly.
- **Scopes:** re-emit Spring, Matcher, Color/Text, and Calc, check the four
  recorded Rust digests, and compile and run all 67 original tests with the
  locked Heme runtime. Rust and Cargo must come from the same toolchain.
- **Corpus:** audit and attempt emission for all twelve standalone programs.
  Named expected refusals must match a source-spanned diagnostic and leave
  no Rust. When an entry emits, compile its Rust and compare exit status,
  streams, and files against the recorded Blood cases.

`data/legacy-inputs.tar.xz` contains the 15 pristine report pairs from the
MIT historical data archive, the pristine authored fixture reports, the 34
exact mutation payloads, and the seven v5 source files verified against the
historical source pins. The latter are source, not a shipped old binary.
The historical preparation scripts remain independent ways to verify or
reconstruct those bytes. `@DATA@` and `@WORKSPACE@` in the manifest templates
are rebased at runtime; the converter still verifies the report digests and
full projected workspace identity. Mutation payloads are **test data only**.

`data/smoke-reports.tar.xz` contains actual R3b checked and V26 Surface reports.
For each fixture, stage the pinned `std/` and the two source files under
`app/`, with workspace members `std` and `app`. Capture
`blood-facts WORKSPACE FRESH_DB --batch app/program.blood`, extract the
`facts` envelope's report, and run
`blood-syntax WORKSPACE/app/program.blood app/program.blood`. These reports
are cached so CI can run without a compiler-reader bootstrap.

`data/scopes.tar.xz` contains the 22 files from the pinned `stage --prepare`
projections and their real R3b/V26 report pairs, not generated Rust. The
bootstrap restores the pinned `std/`; the converter checks the workspace
and report identities, audits every declaration, and regenerates the Rust.
See [the direct conversion guide](../../stage/DIRECT_CONVERSION.md) for the
original scope definitions, byte baselines, and independent paired verifier.

`data/corpus-reports.tar.xz` contains actual R3b and V26 reports for the
[twelve standalone programs](../../corpus/README.md). One compiler batch
checked `programs/*/main.blood` with pinned `std/`; the bootstrap restores
those same source bytes. Every audit uses the complete report set but
requests only one program entry. Expected refusals live in
`corpus/conversion-expectations.json`, not in any converter rule.
