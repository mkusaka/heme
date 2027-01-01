# Historical v6 local-text-loan authority refusals (10 controls)

This is a portable reconstruction of the mutation-only sections of the two
retained historical v6 runners. It uses the **same original report bytes**
as the v5-r2 scalar-controls fixture in `../fixtures`. The old all-in-one
runners used machine-specific working paths, build receipts, and unrelated
build/test setup; those paths and private logs are not published here.

## Exact historical evidence

The historical native v6 binary was SHA-256
`071de2a7fb5cdbfcc88e8f4bceea37e7ca6261a668d88b2d0776a161d7457567`.
See [`../../local-text-loan/source-manifest.json`](../../local-text-loan/source-manifest.json)
for the pinned source patch chain. `observed-v6.json` binds the actual v6
check/build and the ten actual audit-only reports, including the unmodified
positive control, all expected facts byte hashes, actual audit/command/exit
and output hashes, exact 15-file ordered input fingerprints, and the two
historical generator-source hashes. The retained archive's full member
checksums (404/404) and CRCs were independently verified during handoff.

Historical native outcomes were eleven **ordinary exit 1** audits, with
no guard or signal. The unmodified `switchblade.parse_cli` advanced beyond
the original indexed borrow at UTF-8 bytes `14338..14345`, then refused
later unsupported checked expressions at `16875..16910`. It was **not** a
successful whole-root conversion. Every one of the ten synthetic controls
returned a real audit with the selected parse_cli root refused at the
original `14338..14345` span. Nine had the original borrowed-text diagnostic;
`root-release-take` had the exact checked read-access diagnostic instead.
The actual historical native results are retained evidence, not newly
executed results of this handoff.

| Exact mutation name | Historical edited field(s) |
|---|---|
| `missing-holder-loan` | remove unique holder Place8 loan |
| `wrong-representative` | lender `[103]` → `[9]` |
| `wrong-erased-path` | lender `[103]` → `[3]` |
| `view-lented` | checked op100 arg0 `lent: false` → `true` |
| `root-release-take` | checked Use5 and checked ops66/68 arg0 release `read` → `take` |
| `incomplete-access-facts` | exact Access row `facts_complete: true` → `false` |
| `wrong-access-identity` | exact Access row `identity_match: true` → `false` |
| `wrong-access-defid` | exact Access row `id_lo: 13329` → `13330` |
| `missing-access` | remove unique actual Access row |
| `duplicate-access` | duplicate unique actual Access row at its index |

The generator uses exactly the historical JSON serialization (`sort_keys=True`,
`indent=2`, `ensure_ascii=False`, final newline). It reconstructs all ten
complete historical mutated report SHA-256s, not just the changed fields.
The original shared report is never modified. Each persisted synthetic
report is a negative-control test input, **not** compiler evidence.

## Verified offline data-only entry points

From this directory, with the shared fixtures in `../fixtures`:

```sh
python3 -B generate_v6_controls.py verify-data
python3 -B -m unittest -v test_v6_controls
# Optional: materialize the ten complete mutant facts in a fresh directory.
OUT_PARENT=$(mktemp -d)
python3 -B generate_v6_controls.py prepare --out "$OUT_PARENT/mutations"
```

In the handoff, the actual `verify-data` entry point reconstructed 10/10
historical mutated report hashes, and all five offline unit tests passed,
including `prepare` writing all ten reports into a temporary directory.
Wrong original Access authority, wrong expected mutation SHA, unknown
mutation name and an incomplete context are explicitly refused. These
commands do not execute the converter, Rust, or the original application.

The shared fixture is only the original target file's facts/Surface.
**Do not run the historical v6 negatives against a singleton/empty
manifest.** The actual original `parse_cli` audit required fifteen files.
A missing dependency can produce a false positive refusal. The
`exact_ordered_context_files` and `exact_manifest_header` in
`observed-v6.json` specify the historical whole manifest by relative paths
and report fingerprints, without historical machine paths. Use the [common context-preparation recipe](../common/README.md) with
`prepare_original.py manifest --scope cli15` to obtain an exact
relocated full manifest and an unmodified original source workspace. The
old pathful manifest SHA is a historical record only: relocating file
paths legitimately changes that manifest's bytes. The normalized facts,
Surface and source bytes themselves must match every original pin. A
fresh reader build with a different exporter identity is not automatically
an exact historical input; do not rewrite its identity just to match a
hash.

```sh
# MANIFEST points to the exact relocated original 15-file input, not a
# generated fixture manifest. With it, both commands check all original
# source/facts/Surface identities before mutation reconstruction.
python3 -B generate_v6_controls.py verify-data --manifest "$MANIFEST"
python3 -B generate_v6_controls.py prepare --manifest "$MANIFEST" \
  --out "$OUT_PARENT/full-context-mutations"
```

With `--manifest`, preparation changes only the target descriptor's `facts`
path and `facts_sha256` in each fresh manifest; all dependency records stay
unchanged. The 14 additional report pairs are not committed here and do not
need to be copied into every case. No historical raw logs or binaries are
required for data-only mutation reconstruction.

The handoff also actually verified all 15 recovered original report pairs
and their matching original source files through the `verify-data --manifest`
entry point, and prepared/checked ten full-context manifests offline. Only
the two target descriptor fields differed. This was a **selected 15-file
context data-only check**, not a native replay or an execution using a
freshly reconstructed 2,267-file full workspace.

## Optional real native replay (not executed in the handoff)

Build the exact v6 source chain using the pinned official stock Blood
compiler as described in the linked v6 source recipe; keep the accepted
build receipt and its actual executable SHA-256. The command below is an
explicit, audit-only future reproduction entry point. Supply the full
original manifest and an already-built, executable native consumer whose
SHA-256 is pinned from that real build receipt. The script reports whether
the executable hash equals the original historical v6 hash; a separately
built binary is not relabelled as the historical one.

```sh
python3 -B generate_v6_controls.py replay --manifest "$MANIFEST" \
  --emitter "$V6_EMITTER" --emitter-sha256 "$V6_EMITTER_SHA256" \
  --out "$OUT_PARENT/actual-replay"
```

The native replay additionally requires the full 2,267-file original
workspace verified by the common preparation helper before and after
execution; the selected 15-file context smoke alone is insufficient.
The replay checks the unmodified original positive audit first and then all
ten negatives. It requires actual ordinary exit 1, exact complete raw
historical audit hashes and JSON, correct emitted/selected scope, actual
stdout/stderr hashes, no guard/signal, unchanged original context and
prepared mutant pins. A missing output, import error, unrelated diagnostic,
changed hash or resource/timeout refusal **fails** the test. Linux native
children use a finite time/AS limit and private HOME/TMPDIR. No generated
Rust, original source test or application is executed. Resource guard
failure is an explicit non-result, not negative-control success.

This package is suitable for adding the offline mutation reconstruction
checks to CI now. Real native replay still requires a separately verified
complete context and a real accepted v6 build; this handoff did not execute
that replay or change the existing CI workflow.
