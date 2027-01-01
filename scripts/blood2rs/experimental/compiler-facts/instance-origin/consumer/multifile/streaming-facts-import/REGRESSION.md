# Streaming facts importer regression

This verifier compares two **already built** native Blood2rs consumers with
caller-pinned SHA-256 identities and one authenticated v1 input manifest.
It exercises their real local `--audit` entry point and, optionally, positive
root `--manifest` generation. It never executes generated Rust or an original
application and does not compile either consumer. The supplied SHA-256 values authenticate
the caller-selected artifacts; this verifier is not independent proof of their build
or compiler-export origin.

The original manifest, source workspace, report files and binaries remain
untouched. All changed facts are deterministic, explicitly synthetic copies
in a fresh private output directory. A synthetic control is not compiler
evidence. The verifier recomputes the native v1 source workspace digest and
checks all original source/report/manifest/ELF bytes before and after every
actual call. It uses the repository's pinned existing Linux resource-guard
helper and an offline, fresh private HOME/TMPDIR. The default helper path assumes
this package is under `consumer/multifile/streaming-facts-import/` in the repository;
when testing a separate source copy, pass the exact repository helper via
`--guard-module`. Its public source SHA is checked before loading.

## Source-only tests

From this directory:

```sh
python3 -B -m unittest -v test_verify_streaming_facts_import
```

These tests exercise the deterministic byte-edit recipe, duplicate-key
behavior in the reference model, UTF-8 offsets and path/digest validation.
They do not establish actual Blood2rs parity.

## Actual comparison

Set the absolute paths and independently obtained SHA-256 pins for both
native executables and the actual manifest. Select a moderate-size exact
compiler facts report already listed in the manifest. For a multi-file
manifest, `--control-file` is required; all other files remain part of
the original context.

```sh
python3 -B verify_streaming_facts_import.py \
  --baseline-elf "$BASELINE_ELF" --baseline-sha256 "$BASELINE_SHA256" \
  --tuned-elf "$TUNED_ELF" --tuned-sha256 "$TUNED_SHA256" \
  --manifest "$MANIFEST" --manifest-sha256 "$MANIFEST_SHA256" \
  --control-file "$RELATIVE_SOURCE" \
  --as-mib 1536 --out "$NEW_PRIVATE_OUTPUT"
```

The output must be a fresh absolute directory outside the original workspace.
Use `--prepare-only` to authenticate and record the planned synthetic
cases without any converter execution. Default synthetic report size cap is
16 MiB; `--max-control-mib` explicitly permits up to 64 MiB. This is a
control-fixture bound, not a converter input limit. Prefer a small actual
report for correctness regression and separately benchmark large original
reports without synthetic copies. Start/stop RAM and disk floors, per-run
timeout and total sequence bound are explicit CLI options.

For a known supported root, add `--root "$EXACT_ROOT" --check-generated`.
The original and shadowed-value metamorphic controls then also compare
complete generated Rust bytes (without compiling/executing them).
Multiple exact roots may be supplied; an ordinary diagnostic-only original
audit is not a successful generation claim.

The default plan includes shadowed top-level expression/call values, escaped
last-key-wins members, invalid shadowed JSON, JSON-vs-identity refusal
precedence, trailing documents, nonobject input, duplicate nested args and
depth-boundary controls. If no original expression row exposes an `args`
member, the two corresponding controls are explicitly marked unavailable.
A final malformed args value is a comparison-only control, because some
actual source graphs have no detached places. No blanket refusal is inferred.

Success requires exact ordinary exit code, optional audit/generated output,
stdout and stderr equality. The precise JSON/identity controls must return
2 with the expected diagnostic and no output. A trap, signal, guard or
missing original audit is not a parity success. Preserve partial receipts
if a sequence stops. Individual controls can be selected by repeated
`--case NAME` after reviewing a `--prepare-only` plan.

This is a correctness regression, not a speedup or full-application
conversion claim. Time and sampled RSS in the receipts are observational.
