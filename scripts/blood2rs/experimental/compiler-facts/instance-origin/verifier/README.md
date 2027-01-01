# Independent R1 Instance and Plain evidence gates

These are read-only, exact-data verifiers for the reviewed Blood 0.0.28
compiler source pin and Switchblade v0.1.25 **static** Link query. They do
not invoke a compiler, Cargo, linker, provider, target program or network.
They do not claim a completed application conversion.

The R1 report retains the original Instance proof schema and adds a distinct
Plain proof class and actual capture/origin/reason observations. The old
Instance gate and old verified baseline are immutable inputs. The new full
Facts decoder reads the Pack stream from byte zero in exact pinned field
order; it validates the actual release, loans and drops at their decoded
coordinates, and all remaining fields plus complete flag. Similar bytes
elsewhere in a FactsSig are not ownership evidence. No generated parent or
semantic eligibility is inferred. A failed row is retained as a refusal,
not relabeled. The original first receipt can be explicitly supplied so
the new separate revalidation proves that only the ambiguity resolution
changed, and verifies the old accepted data unchanged.

## Run local synthetic tests

```sh
cd /absolute/path/to/this/directory
python -B -m unittest -q test_portable_origin
python -B verify_origin.py --help
python -B verify_expanded.py --help
```

These tests are synthetic data controls, not actual compiler results.

## Actual proof replay

Use `verify_origin.py --scope fixture|full|mixed` with explicit absolute
paths and operator-recorded SHA-256 pins for the **actual** reviewed source,
patch, parser schema audit, build receipts, executable, run directory and
actual raw report. Supply the exact earlier accepted Instance validators
and their old compiler source evidence using `--validator-dir` and
`--old-compiler-source`. The original Instance gate remains distinct.
`--scope source-only` performs only exact source review and can never
produce an accepted semantic report. The full verifier accepts the reviewed
R1 source and the exact historical baseline; updating any pin requires
reviewing the new producer and evidence, not replacing a failing hash.

An actual full replay additionally takes the prior raw report and source,
prior input/command/setup/result receipt hashes, the reviewed current
projection, and an explicit manifest of the five historical actual Surface
reports. The syntax manifest is a JSON object keyed by exact logical
source path, each value `{"path":"/absolute/report.json","sha256":"..."}`.
The old raw evidence and each report's canonical digest are fixed reviewed
pins. To replay the separate exact-Facts revalidation, also provide
`--prior-first-gate` and `--prior-first-gate-sha` from the previous strict
actual receipt. The verifier checks complete old/new row identity and all
original accepted proofs before recording the newly resolved offset.

The normal tiny fixture uses `--fixture-source`, `--git-init-sha`,
`--prior-report`, `--prior-report-sha`, and `--prior-source`. A mixed
fixture may have no prior actual successful closed proof; it must retain
its own source and invocation receipts. The explicit flags are documented
by `--help`; do not use synthetic receipt values as actual provenance.
All output is written to a new path; originals are not modified.

The separate `verify_expanded.py` consumes the actual prior full R1
report and exact-Facts gate, the original first independent gate, explicit
deterministic capture plan and derived projection, actual expanded run
and an independent actual parser-only source receipt manifest and pinned
syntax reader. It checks the unchanged whole ordered Link/Calls inventory
(except requested selected flags and the exact run-root path prefix).
Each new selected ordinary proof requires an exact authored source owner
crosswalk. It distinguishes planned capture misses, observed refusals
and accepted proof rows. It does not infer unused code or promote open
template, provider, ABI, or application readiness.

Raw build/command/source evidence is not included in this source package.
Provide it locally as explicit arguments; only actual independently pinned
evidence can satisfy an actual proof gate. Old and new proof classes are
not interchangeable. This workflow does not authorize any app/host run,
deployment, or publication of raw artifacts.
