# Optional ordinary local-text-loan lowering (v6)

This incremental patch applies **only** to the accepted multifile static-text-constant v5-r2 source snapshot, not to the legacy/default emitter or the separate local-provider consumer. The base is deliberately explicit: a prior v5 implementation generated the expected help text but incorrectly accepted a synthetic incomplete Access proof. That predecessor was rejected. The corrected base, first v6 typecheck refusal, and separate minimal type-only repair are recorded by the unchanged `source-manifest.json` (source manifest SHA-256 `02e3557e038906ff552fd649939e14096bc7bc4611c5e1080e0877d659ccb79a`). Exact v5-r2 base manifest SHA-256 `13b7352991aad3f3f7ec9cd3fab01e7c0d956c1e8634c89035a48c12b5d197ae`.

## Why this patch exists

An original Switchblade v0.1.25 `parse_cli` function borrows a `str` from immutable `Vec<str>` into an inferred local. Treating that local as owned Rust `String` would silently introduce a copy or grant an unsupported escape. The patch permits a narrow checked nonescaping local `&str` and keeps explicit source `.clone()` as an explicit owned copy. It does not grant general Rust borrow lowering or transform an arbitrary failure set.

The native ordinary converter uses exact source/Contract identity (including the pinned `std.Vec` slot), complete solved-concrete Access and typed/checked operation/place graph agreement, a unique exact holder loan, its erased-path lender identity, bounded lexical uses, actual end/drop points, no owner mutation/transfer or holder escape, and the permitted exact read/transient view/explicit copy uses. In particular a typed name, a matching type spelling, or a synthetic report missing Access does not suffice. The original index conversion and bounds-trap behavior are retained; no all-input bounds or whole-app proof is claimed.

## Actual narrow result

- Blood compiler pin: `c3b7430d145ebedb7248e0b92a86780d14c8c211` (official 0.0.28). Switchblade source pin: `2398cb866bc79787ecbebb255540b96c3591e1c4` (v0.1.25).
- Official stock compiler: clean check, 418 definitions, 0 diagnostics. Actual native emitter built (SHA-256 `071de2a7fb5cdbfcc88e8f4bceea37e7ca6261a668d88b2d0776a161d7457567`).
- Seven preceding generated outputs are byte-identical to the corrected v5-r2 baseline; the exact 8022 UTF-8 bytes of the original CLI help constant pass one unchanged Rust byte-comparison test. All 16 prior scalar-authority native mutation controls and ten new native audit-only loan/Access mutations refuse normally. A separate read-only independent proof-data mutation suite rejected 34 controls; these are not extra executed source tests.
- Actual original `switchblade.parse_cli` audit: 11 selected declarations, 10 audit-emitted, with `parse_cli` itself refused. The original local indexed text refusal at `src/cli_args.blood` bytes 14338–14345 is gone. The next actual refusal is the **direct transient** indexed view `args[i + 1]` (16893–16904) passed into `std.num.parse_u64(...)`, and its surrounding two-failure default (16875–16910). See [the next boundary](NEXT-FRONTIER.md). No complete `parse_cli` Rust was written or executed.
- The exact fixture here is a **synthetic pure source program** for the same generic rule, not a hand-modified Switchblade file. Independent verification decoded four selected actual Plain CFG/Facts proofs out of 464 distinct global Link products and traversed the four-product direct call cone. No host reach or interrupt in that cone; this is not an assertion about the rest of the Link inventory or entire native test harness. The local view loan, explicit copy and original test identity were independently checked. Both the unchanged original authored Blood native test (one uncached **Pure** test) and the emitted, unedited Rust authored test passed 1/1. No manual Rust test harness or source edits. The fixture covers empty, spaced, and Unicode text; input remains unchanged and the explicit owned result outlives the lender scope.
- All original source and generated Rust hashes stayed unchanged. The ordinary emitter inserts the authored test into the root declarations, rather than appending it. The initial overly strict root-prefix gate refused; a separate in-memory one-test insertion comparison then confirmed all 1811 root-only Rust bytes unchanged inside the 1968-byte authored output. Both exact files compiled. No output postprocessing was performed.

These are narrow actual measurements, not a general proof of application translation, or an execution of Switchblade or a real host capability.

## Apply and check the exact source snapshot

Provide the already verified preceding accepted source tree in a **separate** fresh directory. Check every regular file SHA-256 in `source-manifest.json:preimage_sha256`; do not apply on a different input. From that isolated directory:

```sh
git apply --check /absolute/path/local-text-loan.patch
git apply /absolute/path/local-text-loan.patch
```

Check the exact seven `postimage_sha256` files, then load/check/build that fresh native emitter with the official pinned toolchain. The two changed files are `emit.blood` and `semantics.blood`. Keep the baseline and first refusal intact.

```sh
# BLOOD: pinned official stock executable; DB and EMITTER must be fresh.
"$BLOOD" load --stage-only --db "$CHECK_DB" .
"$BLOOD" check --offline --json --all-errors --db "$CHECK_DB"
"$BLOOD" build --offline --dev --db "$BUILD_DB" -o "$EMITTER" heme_b2r_native.main
```

The measured tool identities and exact artifact fingerprints are in `actual-metrics.json` and the portable helper. No bundled ELF or raw external-project compiler output is required for source reproduction. Different toolchain binaries need independent fresh semantic validation, not merely replacing recorded fingerprints.

## Reproduce the same small authored pair

`fixture/` contains all three unchanged authored files. `reproduce-local-text-loan.py` is a portable **source staging and receipt checker**; it never executes a compiler or test. The converter itself is native Blood. Prepare the exact pinned source workspace and use an isolated offline toolchain with explicit reviewed paths for official Blood, patched R3b semantic reader, v26 Surface reader, exact patched native emitter, Rust 1.100.1, Clang 19.1.7, mold 2.37.1 and LLVM19.

```sh
# Set BLOOD_SOURCE to the verified local c3b7430... checkout, READER and SYNTAX
# to the matching reviewed R3b/v26 exes, and EMITTER to the built v6 native CLI.
python3 reproduce-local-text-loan.py prepare --blood-source "$BLOOD_SOURCE" --out "$OUT/source"
python3 reproduce-local-text-loan.py pin-tools \
  --stock-blood "$BLOOD" --reader "$READER" --syntax-reader "$SYNTAX" \
  --emitter "$EMITTER" --rustc "$RUSTC" --clang "$CLANG" --mold "$MOLD" --llvm "$LLVM"
W="$OUT/source/pinned"
"$SYNTAX" "$W/app/loan.blood" app/loan.blood > "$OUT/loan-syntax.json"
"$SYNTAX" "$W/app/loan_tests.blood" app/loan_tests.blood > "$OUT/test-syntax.json"
"$READER" "$W" "$OUT/normal-db" --batch \
  app/loan.blood app/loan_tests.blood std/vec.blood > "$OUT/normal.jsonl"
"$READER" "$W" "$OUT/closed-db" --instances app.main \
  app/loan.blood std/vec.blood > "$OUT/closed.json"
python3 reproduce-local-text-loan.py manifest --workspace "$W" \
  --normal "$OUT/normal.jsonl" --closed "$OUT/closed.json" \
  --loan-syntax "$OUT/loan-syntax.json" --test-syntax "$OUT/test-syntax.json" \
  --out "$OUT/manifest"
M="$OUT/manifest/manifest.json"
TEST='app.local indexed text is borrowed until explicit clone and can return owned data'
"$EMITTER" --audit "$M" "$OUT/audit.json" app.main "$TEST"
"$EMITTER" --manifest "$M" "$OUT/root-only.rs" app.main
"$EMITTER" --manifest "$M" "$OUT/authored-tests.rs" app.main "$TEST"
"$RUSTC" --edition=2024 --crate-type=lib --crate-name local_text_loan \
  "$OUT/root-only.rs" -o "$OUT/libloan.rlib"
"$RUSTC" --edition=2024 --test --crate-name loan_authored_tests \
  "$OUT/authored-tests.rs" -C "linker=$CLANG" -C "link-arg=-fuse-ld=$MOLD" \
  -o "$OUT/authored-tests-bin"
```

All compiler invocations in the measured run had explicit offline/private DB/cache/HOME/TMPDIR, J1 workers/threads, conservative 1.6-GiB process address-space cap, and memory/disk checks. Reader used the exact official `BLOOD_ROOT` and official `BLOOD_STD_STORE`, `BLOOD_QUERY_CACHE_MB=128`, `BLOOD_OFFLINE=1`, `BLOOD_TOOLCHAIN=local`, `BLOOD_TOOLCHAIN_AUTO=0`. The source-only helper takes immutable Git blob bytes for the 681 original std files, plus the three authored app files and exact workspace manifest; resulting 685-file workspace hash is `68f135ba65ff8d0af1ab948444c745e1dbbdaf90d6ebccad615edac418f9105f`.

The helper refuses any different fresh raw evidence before creating the ordinary native manifest. The exact prior independent raw cone/source/loan and test static proof fingerprints are recorded; this strict replay command is **not** a general independent proof verifier. To run the fixture only, require those exact admitted receipts (or obtain a fresh independent source/CFG/Facts and test-scope verification). Do not infer actual purity from listing alone. Native list and run use `BLOOD_STD_STORE=0` for the exact additive std source workspace, fresh separate DB/cache, `BLOOD_NO_VERDICT_CACHE=1`, no host/app invocation. Set explicit pinned Clang/mold/LLVM paths for native tests; dev/test compiler mode `clang`, `BLOOD_DEV_BACKEND=llvm`, `BLOOD_TEST_COHORT=0`, `BLOOD_TEST_VM=0`.

```sh
# Only after exact independent static fixture proof and exact raw/output pins.
(cd "$W"; "$BLOOD" test --offline --json --no-color --list \
  --db "$OUT/blood-list-db" app/loan_tests.blood) > "$OUT/blood-list.json"
"$OUT/authored-tests-bin" --list --format pretty > "$OUT/rust-list.txt"
python3 reproduce-local-text-loan.py verify-list --workspace "$W" \
  --root-rust "$OUT/root-only.rs" --authored-rust "$OUT/authored-tests.rs" \
  --blood-list "$OUT/blood-list.json"
# Exact Blood selection has no execution tier yet. Actual completed native
# execution must report Pure or TargetPure, the same test identity, zero cache.
(cd "$W"; "$BLOOD" test --offline --json --no-color --engine native \
  --db "$OUT/blood-test-db" app/loan_tests.blood) > "$OUT/blood-test.json"
"$OUT/authored-tests-bin" --format pretty --color never --test-threads=1 > "$OUT/rust-test.txt"
python3 reproduce-local-text-loan.py verify-pair --workspace "$W" \
  --root-rust "$OUT/root-only.rs" --authored-rust "$OUT/authored-tests.rs" \
  --blood-list "$OUT/blood-list.json" --blood-result "$OUT/blood-test.json" \
  --rust-list "$OUT/rust-list.txt" --rust-result "$OUT/rust-test.txt"
```

A source-only portable replay of the helper has actually reproduced the exact 685-file workspace tree, checked all eight executable/library pins, reproduced both normalized source facts byte-for-byte from the measured raw blobs, and verified the already executed paired receipts. It does not re-execute those tests.
