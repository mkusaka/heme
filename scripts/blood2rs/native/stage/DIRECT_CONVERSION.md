# Direct Blood-only conversion (v24-compatible)

This route supplements, never replaces, the evidence and source of the
frozen verified v24 converter. Its conversion-only path does not invoke
Python, Cargo, rustc, or the original application. It runs the actual
pinned Git snapshot, Surface reader, official offline Blood checker,
one actual semantic JSONL batch, independent actual Surface reprojection
and the Blood-native emitter. It leaves the existing Python verification
and older converter paths unchanged. No original source is edited.

## Exact base and producers

Apply the corresponding delta only to the exact v24 delivery
`6c4df0fcf687c2d9fd073d183494d44530769a63a07b5241eec98d4026f7226a`
(all 2,859 original delivery files and modes, verified by the v24
manifest; a separately applied patch can have a different local commit).
Use the frozen v24 producer build recipes in `native/README.md` and
the v24 bundle's root README. Linux x86_64, Blood 0.0.28 (pinned
source c3b7430d145ebedb7248e0b92a86780d14c8c211), Switchblade
2398cb866bc79787ecbebb255540b96c3591e1c4. Use exact semantic v2.3,
catalog Surface v25, native emitter v24 Calc-complete; do not mix
candidate Contract/Instance schemas or a later parser.

Official source build for the direct stage, using dedicated fresh
trusted local build and cache directories:

```sh
mkdir "$RUN/direct-stage-src"
cp "$HEME/scripts/blood2rs/native/stage/"*.blood "$RUN/direct-stage-src/"
(cd "$RUN/direct-stage-src"; git init -q;
 BLOOD_CACHE_DIR="$RUN/direct-stage-cache" "$BLOOD_BIN" check --offline --all-errors --db "$RUN/direct-stage-db";
 BLOOD_CACHE_DIR="$RUN/direct-stage-cache" "$BLOOD_BIN" build --offline --dev --db "$RUN/direct-stage-db" -o "$RUN/blood2rs-stage-translate")
STAGE_DIRECT="$RUN/blood2rs-stage-translate"
sha256sum "$STAGE_DIRECT"
```

Set the separate stock Blood compiler's std store and actual Clang
path as in v24. The inspected converter is a native ELF with explicit
fixed arguments for digest-pinned executables. Only the outer shell,
ordinary Linux utilities and Git/Blood tools are needed for this
conversion. Core outputs are not based on the optional old baseline.

```sh
"$HEME/scripts/blood2rs/native/stage/run_native_four.sh" \
 "$RUN/direct-four" "$HEME" "$SWITCHBLADE" "$BLOOD_SRC" "$BLOOD_BIN" \
 "$(command -v git)" "$SYNTAX" "$READER" "$NATIVE" "$STAGE_DIRECT" \
 4dbade094e492ff38f381b7d699d1cab9522e612b5daf87fe3eaad76f0b43ecd
```

The runner checks the known producer binary and patch digests, as well
as the exact two upstream Git HEADs. The direct program also validates
executables, sources and stage outputs, transport identity, every
recognized old Surface field, actual checked test anchors, ValueBody
proof relationships, and exact allocation guard IDs and limits.
A new output directory is required; malformed, unavailable or
unsupported data makes the command fail closed. Use
`BASELINE=/absolute/path/to/v24/native-four` if those prior Cargo-tested
outputs are present; this adds a separate `cmp` after each conversion.
The runner accepts optional trailing scope names (`spring matcher color
calc`) and local resource-stop settings.

For an arbitrary *supported* spec, call the same native binary
directly with the `--translate` argument list in its usage; pass the
target specification digest, Git/Blood source and tool binary digests,
exact v23 semantic patch digest, and a new absolute output directory.
The scope must be an explicitly selected capability-free single
package; **not** a claim of arbitrary full-program support.

After success each scope has `receipt.json`, `stage/receipt.json`,
raw official check results and JSONL, independently projected reports,
checked audit and `generated.rs`. `rust_checked:false`,
`tests_executed:false` and `host_executed:false` are deliberate.
No Cargo project is synthesized by this path. To verify the exact
existing v24 results use the unmodified v24 `native_scopes.py --verify`
command, or compare its tested generated source with the corresponding
fresh direct output. `compare_native_pipeline_v2.py` is an optional
independent **Python evidence validator**, not a conversion dependency.
The full v24 Cargo/offline lock/paired original test verification,
independent portable proof checks and initial frozen tree validator
still use Python. Full application service/instance/effect/FFI and
host integration remain outside this verified subset.
