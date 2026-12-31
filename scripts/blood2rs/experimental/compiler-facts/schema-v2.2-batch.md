# Experimental compiler facts batch transport v2.2

This is an additive transport for the verified v2.1 compiler sidecar (schema 2,
schema_revision 1). It changes only `compiler/drive/facts_report.blood`.
No emitters, target.py, runtime, solver, type checker, or existing single-file
report formats are changed.

Blood source pin: c3b7430d145ebedb7248e0b92a86780d14c8c211 (official v0.0.28).
Old verified adapter SHA256:
af6b5631772afd3eab4e0b30c2b41bc02d7093c0d7815d94d262d0952b02af56.
The new full patch applies directly to that upstream Blood commit; the
incremental patch applies after the old v2.1 full patch.

Reader command (internal, use wrapper for trusted results):

```sh
blood-facts-v2.2-batch CHECKOUT EMPTY_DB --batch RELATIVE.blood OTHER.blood
```

The reader computes the selected source hashes, uses the union of exact relative
and checkout-absolute path keys as `check_paths`, prepares one QuerySession
with the actual Check/Access products, and projects all selected inputs in
that one session. For each requested input it emits two JSONL records in order:

```json
{"kind":"facts","report":{"version":1,"schema":2,"schema_revision":1,"source_file":"..."}}
{"kind":"syntax","report":{"version":1,"file":"..."}}
```

The nested structures are the original v2.1 reports, not fused declaration
graphs or inferred facts. A reader failure, a missing or extra row, duplicate
JSON keys, mismatched source identities/digests, or any workspace/reader/patch
digest drift makes the entire batch unusable. The wrapper saves original
JSONL/stderr/return code, validates per-file ranges/anchors and source and
workspace hashes using the existing v2.1 contract, then publishes a regular
schema-1 `reports.json` import manifest **only on complete success**.
The source checkout must be static, offline, with exact pinned dependency
sources and no symlinks. A digest is not a substitute for immutable inputs
against malicious concurrent edits. The batch does not make unsupported facts
available; empty semantic projections remain a refusal. No claim of full
Switchblade conversion or whole-application memory capacity follows from
a small selected-source test. Larger workspaces may require batching into
measured bounded groups.

## Reproduce the five-file proof

Use official Blood 0.0.28 and its pinned source, offline with local matching
std. Source-only compiler patch:

```sh
build-reader-v2.sh BLOOD_CHECKOUT NEW_BUILD_WORK compiler-v2.2-batch.patch
```

(The existing isolated native build script names its output blood-facts-v2;
pass that executable as READER.) Do not overwrite the verified v2.1 reader.
Use the exact staged Spring workspace, which includes five original
Switchblade sources, matching std, and pinned package manifests. Its digest
must equal 3ed4e3912b2d8524093dae68b8f081746bf8707fa68db06f05c1fe45b82f903e.
The comparison gate requires independent actual old v2.1 per-file outputs
and all 10 old reader exits 0, plus the new batch exit 0.

```sh
python3 -B run-v2.2-batch.py --checkout SPRING_ROOT \\
  --reader READER --patch compiler-v2.2-batch.patch --out NEW_BATCH_OUTPUT \\
  --file libs/ui/motion.blood --file libs/ui/motion_tests.blood \\
  --file libs/ui/motion_tokens.blood --file libs/ui/spring.blood \\
  --file libs/ui/spring_tests.blood
python3 -B verify-batch-v2.2.py --old OLD_V21_OUTPUT --candidate NEW_BATCH_OUTPUT \\
  --source SPRING_ROOT --reader READER --patch compiler-v2.2-batch.patch
```

The comparison preserves every raw semantic top-level key and every row
(including duplicates, treating only top-level fact table order as unordered);
the full syntax JSON, including array order, must match. It independently
validates the normalized wrapper output as well.
`test-transport-v2.2.py OLD_V21_OUTPUT SPRING_ROOT` is explicitly a replay
unit test, not evidence of a native batch run.

## Actual verified result

The pinned official compiler built the additive patch natively on Linux x86_64
on 2026-12-31 (16:51:42–17:13:52 UTC including isolated stage-only load, exit 0).
Full patch SHA256 b36a2f6be208d9b9b8583d19b78f441045488e010c6b33218e0d4e30459bf749.
Executable SHA256 3b87be7d6ba8234893a9d0f23e3fcff842780a671a3c66e592e561913608c44e.
A copied immutable object cache was used for the separate build; only 7 LLVM
tiles required codegen (8.887s). No verified earlier source, cache or binary
was changed.

All five exact Switchblade v0.1.25 Spring/Motion inputs (upstream commit
2398cb866bc79787ecbebb255540b96c3591e1c4) were read in one QuerySession,
122.670s reader wall-clock, exit 0. Every key and row of the raw semantic
payloads and the entire raw native syntax JSON matched the ten actual
independent old v2.1 invocations (five fact and five syntax) in the canonical
comparison. 11,065 expression records, 227 legacy direct calls, 551 reference
records, 39 branch-only condition records were preserved without losses or
changes. All five normalized import reports also passed. Duplicate path and
lexical source escape direct batch invocations returned 2 with empty stdout.
The existing single-file and syntax-only entry point was run with the new
binary on motion_tokens.blood and both complete raw reports matched the old
v2.1 reader.

Measured process count 10 -> 1 with unchanged compiler facts is established.
The older independent run's wall-clock performance was not controlled for
concurrent workloads, so no exact speedup multiplier is claimed. This does
not establish resource limits or completion for all Switchblade files.

