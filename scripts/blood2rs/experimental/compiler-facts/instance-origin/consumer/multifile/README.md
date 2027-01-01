# Exact original multi-file generated Rust probes (v0.1.25)

These are three **small, unchanged emitter outputs**, not a hand-written
port of Switchblade or an app build. Their original source license is
included in `SWITCHBLADE-LICENSE`. Original pin:
`2398cb866bc79787ecbebb255540b96c3591e1c4`; compiler base
`c3b7430d145ebedb7248e0b92a86780d14c8c211`, R3b actual exporter
`164e0f38f9b90f168b64cf16d4094498152c5c505faaa91519d6f6968bb584af`.

- `proof_card` / `PanelCard`: actual original two-file scoped native audit
  accepted both declarations, no diagnostic, actual source generation
  succeeded. Locally Rust 1.100.1 built the unchanged generated prefix
  plus a synthetic 16-input test; 1/1 passed. Both written AxPrimer field
  values and the default None arm are tested. Source bytes and generated
  bytes remained pinned; original Blood had not yet run these new cases.
- `parse_mode_arg` / `ViewMode.parse` / `ViewMode`: actual original
  three-file scoped native audit/generation accepted precisely these three
  declarations, no diagnostic. Independent source and exact compiler
  ownership gate accepted only the actual `ViewMode.parse` target:
  six unrelated `control.blood` graphs remain refused and are not admitted.
  The generated output calls the real `heme_rt::made::text::lower`.
  A local locked Cargo fetch failed DNS (no dependencies were obtained,
  no source/lock changed). The dedicated branch CI performed the real
  locked Cargo build and actual generated tests without substituting a
  runtime: [run 53116568697](https://github.com/mkusaka/heme/actions/runs/53116568697)
  succeeded in both jobs; runtime log confirmed Rust 1.100.1, exact
  generated and lock hashes, 110 mode inputs and 16 card inputs,
  each test 1/1 passed. The first Cargo-layout harness refusal
  ([run 53116151677](https://github.com/mkusaka/heme/actions/runs/53116151677))
  remains preserved. This is generated-Rust behavior, not yet the
  original Blood same-input execution.
- Expected view cases cover all 90 written aliases, eight case/ASCII trim
  variations, twelve misses; 110 inputs/220 assertions across the actual
  root and its parse helper. No app, FFI or host run.

The recorded generation files are tiny review/verification fixtures; no
compiled binaries, compiler evidence dumps, or mass generated source.
`prepare_multifile_tests.py --out <fresh absolute directory>` verifies
the exact generated and case hashes then appends tests without modifying
the generator output. `prepare_multifile_blood_source.py` separately
reconstructs a pure comparison workspace from the exact committed original
declaration bytes and 681 pinned Blood std source files; it masks unselected
source while preserving byte offsets. This prep is not a native test receipt.

Runtime verification with the pinned actual toolchain and repository lock:

```sh
rustup toolchain install 1.100.1 --profile minimal
python3 -B scripts/blood2rs/experimental/compiler-facts/instance-origin/consumer/multifile/verify_generated_rust.py \
  --repo "$(pwd -P)" \
  --cargo "$(rustup which --toolchain 1.100.1 cargo)" \
  --rustc "$(rustup which --toolchain 1.100.1 rustc)" \
  --out "$RUNNER_TEMP/blood2rs-multifile-runtime"
```

After fetching the unchanged locked dependency set, `--offline` supports
reproduction using the same Cargo registry. The tool stages an exact committed source snapshot, appends only three
synthetic integration test files in the isolated copy, and runs the real
Cargo `test --locked --no-run -p heme-rt` with the same lock (and
standard dependency/link handling). It verifies the actual Cargo test
artifacts and executes only those binaries. This avoids assuming Cargo's
internal intermediate-artifact directory layout. The first CI build of
`heme-rt` succeeded, but the old script's assumed `target/debug/deps`
layout was refused; the first run is retained. It fails on a changed
lock, source fixture, tool version, compiler or test failure, not by
substituting a runtime.


## Additional verified declaration-only enum default lowering

The original startup root `switchblade.startup_wants_cmd_space` previously
refused because its separate-source `SummonHotkey.Custom` field
`key_ascii: u32 = 0` has an enum declaration default. The narrow new
`enum-default-declaration.patch` is cumulative **from the exact recovered
v26 consumer** (first reconstruct the existing v26 snapshot; check the
preimages in `enum-default-declaration-source-manifest.json` before
applying). Its exact postimages were stock-official checked (396 definitions,
zero diagnostics) and built; actual same-producer native emission selected
and generated exactly the original startup function, SummonHotkey enum
and resolve_summon_hotkey. The earlier two generated outputs remain
byte-identical.

The rule only admits a declaration field with an exact source literal,
actual physical source token/coordinates, actual nominal Contract and
matching unsigned scalar value and type. It does not invent Rust default
fields or support an omitted enum constructor argument: existing
`named enum construction requires every declared field` refusal remains.
The six actual separate synthetic metadata controls (wrong bits, nonzero
high, wrong kind, nonleaf, absent Contract default, coordinated false
syntax+Contract token) all refused with no acceptance; original data
remained immutable.

The additional unchanged generated startup fixture retains **both** original
`@budget(max_heap_allocs:0)` guards (real `heme_rt::testing::AllocBudget` and
Counting allocator). Its source-derived checks cover 162 combinations of
explicit CLI/preference variants and Spotlight state plus 18 helper inputs,
180 total assertions. The dedicated branch runtime CI executes these
with the real locked Heme runtime; until the new run passes this is an
actual source/consumer build and generation result, not a Rust runtime
success. There is no host registration or app launch. Explicit constructor
values are intentional; no claim of omitted-field defaults.
