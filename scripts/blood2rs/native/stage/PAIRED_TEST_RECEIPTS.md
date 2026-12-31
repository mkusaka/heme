# Blood-native paired-test receipt validation

`blood2rs-stage --verify-paired INPUT.json INPUT_SHA256 NEW_RESULT.json`

This is a **read-only evidence replay**, not an original test runner, a Rust
compiler, an emitter, a provider/FFI runner, or a formal equivalence proof. The
normal command is implemented in Blood in `native_test_receipts.blood`; no
Python is invoked by it. Its output states `execution_performed: false` and
`replay_only: true`. The separate [native paired executor](PAIRED_TEST_EXECUTION.md) independently
executes both suites and provides pinned copies of their logs. The verifier can validate the
recorded evidence but cannot authenticate an arbitrary external runner.

## Input

The input has a SHA-pinned closed JSON schema:

```json
{
  "version": 1,
  "manifest": {"path": "/absolute/native-conversion/manifest.json", "sha256": "<64 lowercase hex>"},
  "generated": {"path": "/absolute/native-conversion/generated.rs", "sha256": "<64 lowercase hex>"},
  "audit": {"path": "/absolute/native-conversion/audit.json", "sha256": "<64 lowercase hex>"},
  "rust_list": {"path": "/absolute/verification/rust-list.stdout", "sha256": "<64 lowercase hex>"},
  "rust_log": {"path": "/absolute/verification/rust-test.stdout", "sha256": "<64 lowercase hex>"},
  "blood_result": {"path": "/absolute/verification/blood-test.stdout", "sha256": "<64 lowercase hex>"},
  "source_receipt": {"path": "/absolute/native-conversion/receipt.json", "sha256": "<64 lowercase hex>"},
  "stage_receipt": "/absolute/native-conversion/stage/receipt.json",
  "catalog": "/absolute/native-conversion/index/catalog.json",
  "oracle_root": "/absolute/verification/oracle",
  "profile": "dev"
}
```

The source receipt is the immutable successful `--translate` conversion
receipt, **not** a later verification summary or a manually authored claim.
The stage receipt and catalog are pinned transitively by the actual receipt
chain; the staged source, compiler facts, parser reports, original oracle
workspace, actual generated Rust, audit and supplied logs are independently
verified. Paths must be safe absolute paths, regular bounded files, with no
symlink ancestors. The result path must be new and outside both workspaces.
`profile` is `dev` or `release`; this checker does not run the compiler or
Cargo to select that profile.

## Validation

- Exact reviewed official compiler and emitter executable pin identities plus source/stage/catalog/semantic/syntax identities;
  original Git-source catalog and deterministic byte-preserving declaration
  masks reproduced against the checked staging receipt.
- Exact archived official stage check JSON/stderr digests, matching exits, final source set and successful final exit; complete
  projected workspace digest and separate original oracle workspace digest
  re-read before and after validation.
- Original test source bytes/spans, actual typed and checked declaration
  anchors, unique ownership body, exact original test title/namespace,
  and selected masked declaration identity where applicable.
- Independent complete actual Surface declaration labels (including file-qualified duplicate names) equal the audit roots, selected and emitted sets. Generated `#[test]`/`#[doc = ...]`/Rust ID identity. Rust ordinary literal
  decoding handles quotes, byte/Unicode escapes and rejects malformed input.
  The exact Rust listing and actual pass log each contain the same unique
  IDs, no omitted/extra/duplicate passes or filtered/failed/ignored tests.
- Actual recorded official Blood JSON is an uncached successful native
  (`release` for the pinned release invocation) `Workspace` run: each
  original test path/name is unique, direct, pure, single-case, and its
  observation is complete. No cached, refused, skipped, omitted, partial,
  non-native or unexpected test can become a paired pass.
- Exact parser-projected source `@budget(max_heap_allocs:)` expression
  identity is preserved; generated test-only guards and global allocator
  marker match the audit and conversion receipt. Guard identity does not
  imply production trap or universal allocation equivalence.

The checker uses the exact reviewed official/compiler reader and
patch constants in `pipeline.blood`. A new compiler/reader revision must be
reviewed and those constants updated, not silently accepted.

## Development replay

`replay_paired_receipts.py` is a development-only harness: it invokes this
native command on archived receipts, checks exact prior test/guard
identities, and optionally demonstrates refusals using deliberately corrupted
copies. Neither it nor the native command starts original Blood tests, Cargo,
or generated binaries. For example (paths point to already saved evidence):

```sh
python3 -B scripts/blood2rs/native/stage/replay_paired_receipts.py \
  --stage-exe /absolute/blood2rs-stage-paired \
  --direct-root /absolute/native-four-v24-direct-v2 \
  --unified-root /absolute/native-four-v24-unified \
  --out /absolute/new-replay-proof --negatives
```

The fixture's direct native conversion and independently verified prior
workflow are checked for equal workspace, generated Rust, audit and toolchain
hashes before any old logs are used. The normal `--verify-paired` command does
not depend on this Python harness.

## Initial verified milestone (historical)

The complete isolated stage package passed official pinned Blood 0.0.28
`check` and native development build. The compiler required explicit Vec
annotations for the pre-existing root audit fixture's arrays (the existing
production code is unchanged), explicit Vec in the new synthetic tests, and
cloning borrowed receipt digests. The official native (uncached) test run
executed and passed all 4 new paired-receipt unit tests and all 10 existing
pipeline unit tests, including exact authored-root audit.

Actual replay of previously recorded v24 direct-v2/unified receipts accepted
all 67 original Blood/Rust test pairs and 82 allocation budget guards across
Spring (16/16, 16 guards), Matcher (7/7, 21), Color/Text (20/20, 10), and
Calc selected 9 files (24/24, 35). Every previous original test and guard
identity row matched. All 14 deliberately corrupted local receipts refused
without writing an output. These are verification replays of prior genuine
executions, not 67 new test executions.

The final combined Stage ELF specified in [paired execution](PAIRED_TEST_EXECUTION.md)
also accepted these exact four sets of archived results and rejected all
14 corrupted local controls. That replay did not execute new tests; the
separate final paired-execution route did.
