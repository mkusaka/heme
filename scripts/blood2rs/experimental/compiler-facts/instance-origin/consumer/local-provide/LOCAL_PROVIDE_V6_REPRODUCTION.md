# Exact tiny nested local-provider reproduction (v6)

This is the source-only reproduction recipe for the verified **narrow** pure
nested lexical `provide` fixture, not full Switchblade conversion. It uses Blood
0.0.28 source commit `c3b7430d145ebedb7248e0b92a86780d14c8c211`, the
reviewed R3b semantic reader, v26 Surface reader and v6 nested native emitter.
The v6 cumulative patch and pre/postimage manifest specify the exact
recovered v26 source checkpoint. Build these reviewed sources separately.

The helper `reproduce-local-provide-v6.py` does not invoke a compiler or run
a test. It stages committed Git blobs, checks exact measured tool and
compiler-output fingerprints, builds a native input manifest from fresh
actual reports, and checks the resultant paired receipts. The fingerprints
are intentionally strict; if a locally rebuilt executable or a fresh report
differs, this is a **new experiment** requiring independent verification,
not a reason to edit pins or fabricate output. The measured tool binaries
and raw proof reports are not distributed with this recipe.

## Set explicit local paths

Use a Linux x86_64 environment, Python 3.11+, Git, and the exact stock
Blood, semantic reader, Surface reader, native emitter, Rust 1.100.1,
Clang 19.1.7, mold 2.37.1 and LLVM library. Set these environment variables
to reviewed, absolute local paths; the output directory must not yet exist
and must be outside the input source/tool directories.

```sh
set -eu
: "${BLOOD_SOURCE:?pinned Blood source checkout}"
: "${BLOOD:?stock Blood executable}"
: "${READER:?R3b semantic reader executable}"
: "${SYNTAX:?v26 Surface reader executable}"
: "${EMITTER:?v6 native emitter executable}"
: "${RUSTC:?rustc executable}"
: "${CLANG:?clang executable}"
: "${MOLD:?mold executable}"
: "${LLVM:?libLLVM.so.19.1}"
: "${OUT:?fresh absolute output directory}"
: "${REPRO:?absolute path to reproduce-local-provide-v6.py}"

python3 "$REPRO" pin-tools \
  --stock-blood "$BLOOD" --reader "$READER" --syntax-reader "$SYNTAX" \
  --emitter "$EMITTER" --rustc "$RUSTC" --clang "$CLANG" \
  --mold "$MOLD" --llvm "$LLVM"
python3 "$REPRO" prepare --blood-source "$BLOOD_SOURCE" --out "$OUT"
WORK="$OUT/pinned"
mkdir "$OUT/raw" "$OUT/steps"
R="$OUT/raw"
```

The exact prepared workspace contains 685 source files: 3 authored app
files, 681 official std sources, and one workspace manifest. The helper
verifies committed Git tree `f4446677e01c22f7e953f44a40f3960ce727044b`
and source manifest SHA-256
`80b0a0f94d17b8dff451362f7f4957c1212b8e08203326fd40eab8fcd9394e93`.

## Fresh static compiler proof and real native emission

Run under explicit offline, isolated cache/DB paths and your local resource
guards. For example, this Linux command wrapper caps each process's
address space to 1638 MiB via `prlimit` and wall time to 180s via `timeout`.
A signal/timeout/nonzero exit is a refusal, not observed success.

```sh
TOOL_PATH="$(dirname "$CLANG"):$(dirname "$MOLD"):$(dirname "$RUSTC"):$(dirname "$BLOOD"):/usr/bin:/bin"
run() {
  label="$1"; shift
  slot="$OUT/steps/$label"
  mkdir "$slot" "$slot/home" "$slot/tmp" "$slot/cache" "$slot/pkgs"
  env -i PATH="$TOOL_PATH" LC_ALL=C HOME="$slot/home" TMPDIR="$slot/tmp" \
    LD_LIBRARY_PATH="$(dirname "$LLVM"):$(dirname "$(dirname "$CLANG")")/lib" \
    BLOOD_ROOT="$BLOOD_SOURCE" BLOOD_STD_STORE=0 BLOOD_OFFLINE=1 \
    BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0 BLOOD_JOBS=1 BLOOD_THREADS=1 \
    BLOOD_QUERY_CACHE_MB=128 BLOOD_CACHE_DIR="$slot/cache" \
    BLOOD_PKG_CACHE="$slot/pkgs" BLOOD_CC="$CLANG" CC="$CLANG" \
    BLOOD_DEV_CC=clang BLOOD_TEST_CC=clang BLOOD_DEV_BACKEND=llvm \
    BLOOD_LIBLLVM="$LLVM" BLOOD_USE_MOLD=1 BLOOD_NO_VERDICT_CACHE=1 \
    BLOOD_TEST_COHORT=0 BLOOD_TEST_VM=0 GIT_CONFIG_NOSYSTEM=1 \
    GIT_CONFIG_GLOBAL=/dev/null GIT_NO_REPLACE_OBJECTS=1 \
    GIT_NO_LAZY_FETCH=1 GIT_ALLOW_PROTOCOL=file GIT_TERMINAL_PROMPT=0 \
    timeout 180s prlimit --as=1717567488 -- "$@"
}
(
  cd "$WORK"
  run normal "$READER" "$WORK" "$OUT/normal-db" --batch \
    app/nested_provide.blood app/nested_provide_tests.blood >"$R/normal.jsonl" 2>"$R/normal.stderr"
  run closed "$READER" "$WORK" "$OUT/closed-db" --instances \
    app.main app/nested_provide.blood >"$R/closed.json" 2>"$R/closed.stderr"
  run provider-syntax "$SYNTAX" "$WORK/app/nested_provide.blood" app/nested_provide.blood \
    >"$R/provider.syntax.json" 2>"$R/provider.syntax.stderr"
  run test-syntax "$SYNTAX" "$WORK/app/nested_provide_tests.blood" app/nested_provide_tests.blood \
    >"$R/test.syntax.json" 2>"$R/test.syntax.stderr"
)
python3 "$REPRO" manifest --workspace "$WORK" \
  --normal "$R/normal.jsonl" --closed "$R/closed.json" \
  --provider-syntax "$R/provider.syntax.json" --test-syntax "$R/test.syntax.json" \
  --out "$OUT/manifest"
CLOSED_SHA="$(sha256sum "$R/closed.json" | cut -d' ' -f1)"
run emit-root "$EMITTER" --nested-local-provide-manifest "$OUT/manifest/manifest.json" \
  "$R/closed.json" "$CLOSED_SHA" "$OUT/root.rs" app.main \
  >"$R/emit-root.stdout" 2>"$R/emit-root.stderr"
run emit-authored "$EMITTER" --nested-local-provide-manifest "$OUT/manifest/manifest.json" \
  "$R/closed.json" "$CLOSED_SHA" "$OUT/authored.rs" \
  app.main app.Count.One app.Count app.Stable.Mark app.Stable app.Count.Two 'app.nested provider shadows and restores without changing separate service' \
  >"$R/emit-authored.stdout" 2>"$R/emit-authored.stderr"
```

These are actual target commands and actual generated source. The exact
known static raw bytes were independently checked in the original
experiment, including 464 global Link rows with ready Calls Pack hashes,
and the root's exact four-product direct-call cone and all six checked source-call
lexical provider bindings. Other460 products are not claimed unused. V6 still validates the
current compiler/source/selected-call/literal-body evidence itself.

## Exact original and translated authored test

First select only the original test without executing it. **Do not pass
`--engine` to `--list`**: stock Blood refuses such a combination. Listing
reports the selected name/DefId, not necessarily execution tier. The exact
previous independently reviewed static source receipt includes the one
`app.main` call and scalar equality assertion, pure root/three-provider cone, and
implicit `std.test.Asserts` runner service. No entire harness effects proof
is claimed.

```sh
(
  cd "$WORK"
  run blood-list "$BLOOD" test --offline --json --no-color --list \
    --db "$OUT/list-db" app/nested_provide_tests.blood \
    >"$R/blood-list.json" 2>"$R/blood-list.stderr"
)
python3 "$REPRO" verify-list --workspace "$WORK" \
  --root-rust "$OUT/root.rs" --authored-rust "$OUT/authored.rs" \
  --blood-list "$R/blood-list.json"

# Only after all the exact static/selection gates above succeed.
(
  cd "$WORK"
  run blood-test "$BLOOD" test --offline --json --no-color --engine native \
    --db "$OUT/test-db" app/nested_provide_tests.blood \
    >"$R/blood-test.json" 2>"$R/blood-test.stderr"
)
run rust-compile "$RUSTC" --edition=2024 --crate-name b2r_authored_nested_provider_tests \
  --test "$OUT/authored.rs" -C "linker=$CLANG" \
  -C "link-arg=-fuse-ld=$MOLD" -o "$OUT/authored-tests" \
  >"$R/rust-compile.stdout" 2>"$R/rust-compile.stderr"
run rust-list "$OUT/authored-tests" --list --format pretty >"$R/rust-list.txt" 2>"$R/rust-list.stderr"
run rust-test "$OUT/authored-tests" --format pretty --color never --test-threads=1 \
  >"$R/rust-test.txt" 2>"$R/rust-test.stderr"
python3 "$REPRO" verify-pair --workspace "$WORK" \
  --root-rust "$OUT/root.rs" --authored-rust "$OUT/authored.rs" \
  --blood-list "$R/blood-list.json" --blood-result "$R/blood-test.json" \
  --rust-list "$R/rust-list.txt" --rust-result "$R/rust-test.txt"
```

Re-run the same explicit `pin-tools` command after the last phase to verify
that all tool/library bytes are unchanged. Each command above gets a fresh
private home/temp/cache/package-cache directory; no prior verdict is reused.

The expected actual generated root and authored Rust hashes are recorded in
the helper. Original and translated test identities are fixed by the
authored source; verify actual successful executions, not replayed text,
and retain all raw stdout/stderr, commands and exit statuses. A successful
pair here means one exact authored pure nested fixture, not generic provider or
full application behavioral equivalence. No host application or FFI target
is invoked.

The source-only helper's committed-source staging, eight-tool pin checks,
exact-reference manifest normalization and receipt validation were smoke
tested using the existing actual verified inputs. This portable recipe was
not a second independent compiler/paired test run.

## Actual nested verification boundary

Two actual lexical scopes and six source call sites select the exact outer
Count.One and Stable.Mark, inner Count.Two and unchanged outer Stable.Mark,
then restored outer Count.One and Stable.Mark. The original authored
assertion is `main() == 172717u64`. The measured root module is1757 bytes,
byte-identical in provider-only and additive reports; emitted authored source
has seven declarations including its original scalar assertion. Separately,
the v6 executable refused all ten mutated actual-report controls without Rust.
No stateful, inherited, forwarded, general failure/effect, cleanup, opaque
capability or FFI/host scope is inferred from this narrow result.
