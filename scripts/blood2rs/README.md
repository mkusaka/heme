# blood2rs

Translates Blood sources to Rust. There are two converters here:

| | Whole programs (`native/`, the `bir` route) | The Heme tools (`b2r.py`) |
| --- | --- | --- |
| Written in | Blood | Python |
| Reads | the checked, closed program of the pinned Blood compiler | the sources |
| Result | a Cargo project with everything the program reaches, std included | one item to one item, with the comments, for a crate that people maintain |
| Used for | any Blood program | the 20 tools of this repository |

What has no rule stops with a message and its place in the source; nothing is skipped silently.

## Convert a whole program

```sh
export BLOOD2RS_BIR=/absolute/bir-toolchain/blood-bir     # built once, see below
blood2rs convert PROJECT --entry package.main --out NEW_DIR --build
```

[native/README.md](native/README.md#convert-a-blood-project) has the setup, the options and what happens on a refusal.
No Python takes part. The Blood sources are not changed, and the generated Rust needs no edit.

State on 2027-01-02, Blood 0.0.28, Rust 1.100.1, macOS on ARM64:

- The unmodified [Switchblade v0.1.25](https://github.com/anomalyco/switchblade/tree/2398cb866bc79787ecbebb255540b96c3591e1c4) converts with
  this command, builds, links with its unmodified Objective-C, C and Metal sources, and runs: 17,369 functions.
- It behaves like the original binary in the [10 oracle cases](native/compare/README.md), in 123 commands to its daemon, and in 84 of 86 further
  headless cases, 76 of them compared as images. The other two show a running clock and a moving animation; they also differ between two runs of the
  original, and the animation is equal with `--reduced-motion`. Its window was compared in demo mode only.
- 510 of its own 3,410 tests have run as Rust so far, with the same results as in Blood. 3 more were refused.
- The [12 programs of the corpus](native/corpus/README.md) and the fixtures in `native/bir/tests` give the same output and exit status as in Blood.

Limits:

- The output is not idiomatic Rust. It follows the compiler's checked program: about 270 MB of Rust for Switchblade, 31 MB as an optimized binary
  (Blood: 14 MB). The build takes about 10 to 15 minutes and up to 30 GB of memory.
- The generated files contain no `unsafe`, but they are as safe as Blood's own machine code, not more: the `rt` crate reads and writes memory on the
  word of Blood's checks.
- An optimized build takes about twice the time of the original in `--bench-json`. Searching is still about 14 times slower.
- Not verified: Windows, Switchblade on Linux, its normal mode with real user data, and keyboard and mouse input.

## Earlier route: four pinned scopes from sources and facts

For the currently reviewed four Switchblade scopes, start with the
[normal native workflow](native/stage/DIRECT_CONVERSION.md)
([日本語](README.ja.md#0-mainから使う現在の変換入口)). The Blood-native
Stage CLI collects dependencies from the exact Git source, runs the
official checker and two actual compiler projections, and emits Rust.
Conversion-only `run_native_four.sh` invokes no Python, Cargo, rustc or
original test. The combined `run_native_verified_four.sh` additionally
checks locked Cargo dependencies and executes both original native Blood
and generated Rust library tests without Python in that execution path.
Python remains in initial producer preparation, optional independent
comparison harnesses and the older general experimental workflow below.

The final combined native command freshly checked all four original scopes,
generated Rust byte-identical to the frozen v24/direct proof, emitted 469 original declarations, passed 67 original tests per language,
and preserved 82 source allocation guards (scope executions, not unique original identities).
See the [actual result and hash table](native/stage/DIRECT_CONVERSION.md#actual-combined-four-scope-result). Unsupported semantics refuse;
whole application, service/Instance/effect/FFI and host equivalence remain
unverified on this route; the route above covers them. Use fresh outputs outside all source and toolchain inputs.
A historical delivery patch ZIP is unnecessary for a current checkout.

## Optional compiler-evidence and additional scoped conversion experiments

The normal native Stage commands above are unchanged; their verified four
scopes do not automatically use the later experimental producer or consumer
patches. Start here if you need additional checked ownership, closed-instance,
local provision or original CLI evidence:

- [Closed-instance query performance](experimental/compiler-facts/instance-perf/README.md):
  exact upstream pin, isolated patched compiler build, reproducible O2/worker
  comparison and bounded static queries.
- [Static origin inventory and focused replay](experimental/compiler-facts/instance-origin/README.md):
  the newer separately patched reader, exact product admission and independent
  proof/receipt reconstruction. Of 17,530 original Link products, 321 selected
  products were independently checked; the other 17,209 are not classified
  as conversion failures.
- [Experimental native consumer](experimental/compiler-facts/instance-origin/consumer/README.md):
  first reconstruct the exact emitter snapshot and apply only the documented
  matching patches in a fresh separate source tree. See
  [local provision](experimental/compiler-facts/instance-origin/consumer/local-provide/LOCAL_PROVIDE_V7_REPRODUCTION.md)
  and [multi-file original CLI, presets and onboarding](experimental/compiler-facts/instance-origin/consumer/multifile/README.md),
  including the [narrow transient text-view rule](experimental/compiler-facts/instance-origin/consumer/multifile/transient-fallible-view/README.md)
  and the [streaming native facts importer](experimental/compiler-facts/instance-origin/consumer/multifile/streaming-facts-import/README.md),
  followed by optional [semantic index capacity hints](experimental/compiler-facts/instance-origin/consumer/multifile/semantic-index-capacity/README.md)
  and a [bounded facts read-capacity hint](experimental/compiler-facts/instance-origin/consumer/multifile/facts-read-capacity-hint/README.md).
  Each guide states the exact previous source and tool pins, verification
  gates, actual outcomes and remaining refusals.

These are opt-in source patches/verification recipes, not a replacement
for the official Blood executable, the standard native Stage or the actual
Heme runtime. Keep the exact upstream checkouts, isolated query DB/cache
and resource guards, and do not apply successive patches to different
preimages or bypass a refusal. The additional original scopes produced
24 distinct original declarations and 850 paired assertion observations;
do not add that count to the earlier four-scope count without reconciling
identities. The separate synthetic rule fixtures are not original
declarations. The latest [experiment CI](https://github.com/mkusaka/heme/actions/runs/53133970136)
passed 15 Rust tests across nine exact samples using the real locked
runtime; the additional transient-view fixture uses a separately authored
same-input oracle. Historical Rev3/R1 blockers are recorded at their
respective checkpoints, not the latest conversion failure count. Full
original app conversion, external services and host equivalence remain
unverified. The experiments' dedicated workflows only trigger on their
explicitly named branches.

## Updating a release

From the repository root, use an **existing** `vMAJOR.MINOR.PATCH` tag. The examples use the current pin; substitute the next release when available. Python 3.11+, Git, curl, tar, `patch`, a SHA-256 utility, the official Rust toolchain with rustfmt and Clippy, cargo-nextest, cargo-shear and the workspace test prerequisites are required. Allow room for a second Cargo build. Only run trusted upstream releases: staging isolates files, not the execution of compilers, build scripts or tests.

```sh
./scripts/update-blood.sh v0.0.28                              # complete pass
./scripts/update-blood.sh v0.0.28 --stop-after pin             # inspect tag, commit and checksums only
./scripts/update-blood.sh v0.0.28 --stop-after generate --packages hwc hsqlite
./scripts/update-blood.sh v0.0.28 --stop-after record          # all packages and goldens, no Rust test suite
./scripts/update-blood.sh v0.0.28 --jobs 4 --benchmark         # optional local measurements after checks
```

Each invocation starts a new `target/blood-update/TAG/run-*/` directory. The printed path is `RUN` below. A private Git index under `RUN/repo/` snapshots the working files, **including local changes and non-ignored new source files**. No checkout, commit, staging or patch application takes place in the original repository. Start with a clean tree for a release. Do not run two builds of the same tag concurrently: the reference binaries and compiler cache are shared under `target/blood-update/TAG/blood/`.

1. For a new tag, resolve the commit (peel annotated tags), read the release's `SHA256SUMS.txt` and require one digest per supported host. The proposed pin and checksums live together in `conformance/upstream.toml`. Review them against the upstream release before accepting. The current tag reuses the checked-in pin. `scripts/build-blood.sh` verifies the host archive and checkout and refuses mismatched or unmarked binary caches. Use a fresh directory if upgrading an older cache.
2. Build all reference programs, read their `--version` lines and update tool versions. `upstream.log` lists changed files between commits. `manual.log` highlights `pkg/bsqlite`, `pkg/git` and `std` when changing pins; review the full list too, especially new packages and dependencies. Old revisions must remain fetchable.
3. Run `gen.py` and `edits.py apply` for each registered package. `RUN/packages/NAME/` contains `raw/` (including `messages.txt`, `omitted.txt`, `used.txt`), `patched/` and `log`. Successful packages update generated Rust and the standard-library name lists in the candidate. Other packages still run after a failure. A full pass runs `rt.py check` without overwriting the runtime. If translation and patching succeeded, `RUN/runtime/` contains the proposed files plus `missing.txt`, `skip.txt` and `names.txt`, even when comparison fails. A package-only pass checks neither dependencies nor runtime coverage.
4. Build the conformance runner and record **only from Blood**. Review golden diffs, especially on hosts other than macOS ARM64. The full pass runs parser and property tests, CLI test maps, the standard-library test map, format, Clippy, workspace nextest, cargo-shear, release build, recorded and live conformance. `maps/NAME.log` compares test names, not inputs or assertions. A missing test is flagged unless its name appears in `docs/tools/NAME.md`; review the reason there. Name matches do not establish execution. Each step has its own log. If the release build fails, neither comparison runs. `--benchmark` requests 30 runs in ten rounds with the [benchmark prerequisites](../../benchmarks/README.md); it does not publish tables. Publish only from the reviewed, clean commit with `benchmarks/summary.py`.

### Review and recovery

A nonzero exit or any `issues` in `report.json` means **do not apply the patch as a completed port**. A partial patch is useful for inspection. Passing tests on a candidate that kept an old package is not evidence that its new source was translated. Exit zero refers only to the requested stages. In particular `--stop-after pin` does not verify an archive or build anything.

- **New language feature:** reduce it to a case in `tests/run/`, add a parser or emitter rule and regenerate. Prefer fixing the rule over editing generated Rust. `python3 scripts/blood2rs/tests/test_update.py` runs offline checks for the updater itself.
- **Rejected patch:** inspect the failed hunks and compare `raw/` to the old code. Fix ownership or bindings in `RUN/repo/` and regenerate the patch from the **unpatched** output, never from stale Rust. For example, with `RUN` set to the absolute directory printed by the script:

  ```sh
  mkdir -p "$RUN/rebase"
  cp -R "$RUN/packages/hwc/raw" "$RUN/rebase/hwc"
  (cd "$RUN/repo/scripts/blood2rs" && python3 edits.py make hwc "$RUN/rebase" && python3 edits.py check hwc "$RUN/rebase")
  ```

- **New, removed or renamed files:** check `patched/mods.rs` against `mods.rs`, `lib.rs`, `root.rs` or `mod.rs`; register the tests as well. Module lists contain manual imports and are not overwritten. Stale source markers and collisions with handwritten files block that package. A new generated file is staged for review, not proof that Rust compiled it.
- **Incomplete translation:** compare the old and new Blood implementations and their tests, port uncovered code explicitly, and list omissions with reasons in `docs/tools/`. Inspect `omitted.txt` even when `messages.txt` is empty. Keep `docs/STATUS.md`, test maps and measurements current.

After manual repairs in `RUN/repo/`, run `./scripts/update-blood.sh v0.0.28 --resume "$RUN"` (optionally `--benchmark`). This requires a complete package pass for that pin, re-records goldens and reruns verification **without regenerating**. Its `verify-*/report.json` and `update.patch` are separate; the original generation issues remain for review. A successful verification-only pass does not clear them. Re-run generation after changing a conversion rule. Do not commit inside the scratch repository.

```sh
# From the original checkout, after reviewing every change and resolving all issues:
RESULT="$RUN"  # or the printed RUN/verify-... directory after repairs
git apply --stat "$RESULT/update.patch"
git apply --check "$RESULT/update.patch" && git apply "$RESULT/update.patch"
```

Skip `git apply` for an empty patch. Keep the results until reviewed; remove the specific run directory afterwards. `target/` is disposable, including on `cargo clean`.

The full macOS job in the [upstream comparison workflow](../../.github/workflows/upstream.yml) runs `python3 scripts/blood2rs/edits.py check` to compare the patched files of all registered packages. This is a reproducibility check, not the updater's stricter review gate. It does not include the runtime, handwritten roots or files without a generated counterpart.

### Current translation limits

- The parser builds an AST. Name lookup and local type inference guide the Rust emitter; it does not consume a fully type-checked Blood IR. Overlapping views, evaluation order, effects, unsafe bindings, platform code and specialized data structures can require explicit adapters. Text fixes are a last resort, not the main translation mechanism.
- The 40 targets in `edits.AT` include the 20 CLIs. At v0.0.28, `hbat` (128 diagnostics), `hbench` (8) and `hgrep` (13) require inspection even when existing patches reproduce their Rust. The updater does not install diagnostics-bearing packages or silently accept new diagnostics.
- `gen.py hsqlite` binds `apps/bsqlite` to `crate::engine`. There is no registered generator for `pkg/bsqlite`. Parsing the engine is not translating it. Check [the engine port](../../docs/tools/hsqlite-engine.md) and [the FTS5 example](../../docs/blood-28-performance.md#fts5-after-porting-the-batch-path). Git support is also a subset, especially for `hbat`.
- `heme-rt/src/made` is only part of the runtime. The current pin has unresolved `rt.py check` differences. Recompute `rt.py lists` in a disposable copy, reconcile omitted tests, `rt/sources.patch` and `edits/heme-rt.patch`, then check again. Do not blindly run `rt.py make` over the working tree. The full updater intentionally reports these limitations instead of promising a green run on the current pin.

### Compiler facts experiment (opt-in)

A [pinned compiler-facts prototype](experimental/compiler-facts/README.md) exports typed call and ownership evidence from an isolated Blood v0.0.28 compiler. The optional [emitter experiment](experimental/compiler-facts/emitter.md) applies the reviewed patch only in a historical scratch Heme checkout and compares hbench generation against the original. The previous experiment reduced eight Rational call diagnostics to zero without changing the patched crate; it did not establish general ownership translation. It is not integrated into normal generation, release updates, or builds, and the limits above still apply.

## Checked external targets and the native translator

The original Python generator above remains the default for Heme. The
following opt-in workflow is for other pinned Blood projects, with
Switchblade v0.1.25 as the current acceptance target. It does **not** edit
generated Rust or silently fall back to a pre-existing port.

- [External targets and dependency closure](targets/README.md): stage
  the exact source blobs, repeatedly check with Blood to discover missing
  declarations, generate Rust, then check and execute the source tests in
  both languages. The whole-workspace inventory is distinct from a
  successful translation.
- [Checked compiler facts, schema 2](checked-facts.md) and [the pinned v2.1 reader](experimental/compiler-facts/schema-v2.1.md): consume source
  expression types, resolved calls and intrinsic/trait evidence only where
  the source span and reviewed Rust lowering agree. A coverage receipt
  records things the emitter has not yet consumed.
- [Blood-native generator](native/README.md): an independent native CLI
  that consumes compiler projections and emits Rust itself. Keep the
  Python path for comparison until the native path covers the same
  language and runtime contracts. The new
  [target_native.py workflow](targets/README.md#complete-native-blood-to-rust-workflow)
  drives that native emitter, Cargo and both original named test suites.
  It is not a second Python code generator.

For sequential regression runs, use the acceptance driver, which
preserves every target's receipt and continues after a failed slice:

    python3 scripts/blood2rs/acceptance.py --source "$SWITCHBLADE" --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" --out /new/result

The target documentation explains the required pinned inputs, and the
optional --exporter, --stage-only, and --workspace-check arguments.

The app entry and host symbols are separately inventoried from the exact
source revision by host_inventory.py. abi_layout.py compares concrete ABI
data layouts to tracked headers without linking or executing host code.
abi_contract.py additionally checks reviewed C prototypes and generates
raw Rust FFI declarations for metadata-only typechecking; these are not
safe host call adapters. package_graph.py stages a pure
declared multi-package graph, preserves its package manifests, checks it
with Blood, and attempts to generate dependency Rust crates in order.
A dependency's failed generation/Cargo check blocks the dependent crate;
this driver deliberately refuses entry-bearing, capability, FFI, native
or locked external package boundaries. It is not a desktop application
runner. See [the external-target instructions](targets/README.md).

The finish line for Switchblade is a reproducible checkout-to-Rust build
and its applicable tests without editing either the input Blood or the
generated Rust. A successful slice, static parser inventory, successful
compiler check, or declaration count does not establish that result.
In particular, the multi-package resolver, expansion of compile-time
derivers, foreign ABI/host implementations, and unhandled stdlib and
ownership semantics must be treated as explicit remaining boundaries.

## Use

`paths.py` names the places: `BLOOD_DIR` (the pinned sources in `pinned` or `src`, the compiler in `toolchain`), `B2R_WORK`, `B2R_CACHE`, and `B2R_EXPANDED`, where `derive.py` keeps what the
derives of the sources stand for.

```sh
python3 gen.py hsed ../../crates/heme-sed/src          # one tool or package; prints what has no rule
python3 rt.py make                                     # heme-rt/src/made: the functions of std that all tools use, and their tests
```

- A tool needs a line in `TOOLS` of `gen.py`: its name, the directory of its sources, their namespace, and the packages it uses with their Rust crates.
- `gen.py` writes everything in `src` but `root.rs`, `lib.rs`, `bin.rs` and `raw.rs`. Never edit its output: a wrong line is a missing or wrong rule (but see below for "Hand edits"). It also writes `used.txt`, what the tool uses of std.
- `names/` has these lists for all tools, and those of heme-rt itself (`rt-*.txt`). One `heme-rt` serves them all. With the tests of std, `ONLY=only.txt` keeps parts out that only a test would need, and
  `std-tests.tsv` has the reason for each test that is left out. `std_tests.py` checks that list, `replaced.py` that of the functions that are not translated.
- The messages of `gen.py` must be empty before compiling makes sense.
- Some tools have lines that are changed after the translation, above all where Blood reads one field through a view while a method changes another. The page of the tool lists them under "Hand edits". Make them again
  after translating.
- The tests of the sources (`*_tests.blood`) become `src/tests/*.rs` and run with `cargo nextest run`.
- The binary comes from `heme_rt::main!`, which keeps the arguments as bytes and occupies closed standard outputs.
- Try tools that write to their input files only in a throwaway directory, with the binary set to `chmod a-w`.

Whatever a translation uses besides Blood and the translator is named on standard error (`paths.part`). A file from outside of the repository stops it: nobody could make the same again. `B2R_OUTSIDE=1`
allows it, for trying something out.

`B2R_JOBS` sets the number of workers (2). The syntax trees are kept in `B2R_CACHE` under the contents of parser and source, so all copies share them.

## Files

- `bparse.py`: the parser. `b2r.py`: names and types (`World`), and the writer (`Emit`). `b2r_std.py`: rules for functions of std that Rust has.
- `gen.py`: one program or package. `genrt.py`: the functions of std that programs use, to `heme-rt/src/made`. `gentest.py`: tests of std.
- `stage.py`: puts sources in another order before `gen.py` reads them, for `git`, `gitindex`, `hfd`, `hgrep` and the three codecs of `std.compress`. It changes names of packages and nothing else.
- `rt.py`: runs `genrt.py` with everything that it takes, all of it here: the lists in `names/` and `rt/`, and `rt/sources.patch`. `rt.py check` compares the result with the crate.
- `fixes.py`: replacements in the text of `heme-rt/src/made`, each with its count. A last resort; it does not touch programs.
- `tests/run`: small Blood functions, run by Blood and as translated Rust, and compared. Every new rule gets a case here, whose functions and types have a prefix of their own. `check.sh` asks Blood whether it takes them.
- `rustfns.tsv` and `rustfns.py`: functions of Rust under a name that Blood has too, and which of them the converter may write.
- `tests/ir`: compares calls, overflow, widths, and signs with the output of Blood's compiler.

## What to know about the output

- `u64` stays `u64`; an index gets `as usize`. `Bytes` is `Vec<u8>`, and `Str` is one alias in `heme-rt`.
- Overflow stops the program (`overflow-checks = true`), except in functions with `@overflow(wrap)`, which use `wrapping_*`.
- A function that fails in several ways returns `rt::OneOfN<..>`, its members sorted by name. Conversions are written out.
- `priv` becomes `pub(crate)`.
- Names that the converter makes up end in `__`, so that they cannot hide a name of the program.
- The parts of a list, call, or literal are worked out from left to right. Where one has to come early for the borrow checker, everything in front of it that may do or stop something comes along.

## `unsafe` and what is public

- What Blood marks `priv` in `std` is `pub(crate)` in `heme-rt` (`vis.py`). `raw`, `ffi` and `term_exit` are private: they take addresses as numbers.
  A function of them that a program needs is made public by itself. If it asks something of its caller that the types do not say, it is a
  `pub unsafe fn` with a `# Safety` section. `reach.py` lists every safe public function through which a number becomes an address.
- `rt::held` is written only where a plain borrow does not compile. A translated program has no other `unsafe`.
- The lints `unconditional_recursion`, `unreachable_code`, `unused_must_use`, `overflowing_literals` and `arithmetic_overflow` are forbidden in what
  is written, and `lints.py` looks for them with every `allow` taken out. `unused_assignments` is allowed, because Blood wants a first value for
  every variable; compare a new one with the source.

## Hand edits

`edits/` has every line of a translated crate that is not the output of `gen.py`, as one patch for each package. After a change of a rule or of Blood:

```sh
python3 gen.py hfd OUT && python3 edits.py apply hfd OUT   # stops where a patch does not fit; look at that place
python3 edits.py make hfd                                  # writes edits/hfd.patch again from what the crate has
python3 edits.py check                                     # translates everything, applies, compares with the crates: 0 lines may differ
```

`root.rs`, `lib.rs` of a program, `bin.rs`, `raw.rs`, `mod.rs` and what else `check` names at its end are written by hand as whole files and are not in the patches.
`edits/heme-rt.patch` is the same for `heme-rt/src/made`; `rt.py patch` writes it. The rest of `heme-rt/src` is written by hand.
Lines changed (removed and added), and why. The page of each tool in `docs/tools` has the places.

| Package | Code | Tests | Reason |
| --- | ---: | ---: | --- |
| `cli` | 15 | 0 | `Bytes` and `Vec<u8>` are one type in Rust, so one of them reads its option through a type of its own |
| `csv` | 0 | 13 | The grammar test compares errors at run time because derived equality is not const in Rust |
| `hbat` | 24 | 56 | `unsafe` with its reason around calls that take a handler or fork; a child that is taken out of its place |
| `hgrep` | 79 | 18 | `unsafe` with its reason around the calls that start a decoder; buffers that leave their owner while they are read, as in `hfd`; the names of its variables |
| `hfd` | 143 | 38 | A buffer of the walk is read while a method changes the rest: it is taken out and put back. The name of the language in the help. Tests: names of files of this repository, a message on failure, `git` without the settings of the user |
| `hdu` | 42 | 2 | As in `hfd`, for two functions; the order of two `&mut` in one call; two lists given back after their last use; the name of the language |
| `gzip` | 77 | 0 | As in `hfd`; the main loop of the decoder checks its bounds once for each round |
| `zstd` | 85 | 0 | As in `hfd`; copies inside of one buffer, and the main loop, check their bounds once |
| `deflate` | 2 | 18 | A borrow spelled out |
| `fuzzy` | 34 | 0 | The two rows of the matrix are picked once for each row, so that Rust sees that they are different and drops checks of bounds |
| `hsd` | 43 | 6 | Bounds checked once in two loops; two large buffers freed after their last use, as Blood does; an early return inside of an expression; `ref` in patterns of tests |
| `hjq` | 62 | 112 | A value that is given away in a deferred block; one loop in a function of its own, which saves a call for each leaf; the name of the language. Tests: a stack of 256 MiB, as Blood's main thread has |
| `hbench` | 68 | 0 | `unsafe` with its reason around the calls that prepare a child; paths of functions of `raw.rs` |
| `walk` | 9 | 6 | `mut` that is not needed; a borrow that needs no `held` |
| `gitindex` | 0 | 54 | `git` without the settings of the user, who may sign commits; a borrow of a value that ends too early; text compared with text |
| `terminal` | 3 | 17 | `unsafe` around `fork`; one test reads the intermediate code of Blood's compiler and is ignored; a text that is given away twice |
| `hloc` | 2 | 2 | The name of the language in the help |
| `hsort` | 78 | 85 | `sysctl`, which `bsort` declares as an `extern service`, for the size of the memory; the sign of a number without a branch, at eight places. Tests: the layer that counts how often it is asked for the width of the pool, for which the trait of `heme-rt` has fewer functions; a view that becomes an owned text |
| `hsed` | 0 | 4 | A counter behind a lock is read, not borrowed |
| `hpm` | 2 | 0 | A comparison through a reference |
| `tui` | 0 | 2 | Rust ends with another signal when memory runs out |
| `heme-rt` | 0 | 66 | Types that stand only in Blood's source; owned texts and views of them; bytes behind the length of a list, which Rust has no safe way to read |

The other 20 packages have none. Rules could take over: borrows, `mut` and `ref` that are spelled wrong (`walk`, `hpm`, `deflate`, `gitindex`, the tests of `hsd`),
the early return in `hsd`, the order of two `&mut` in `hdu`, the values given away in deferred blocks in `hjq`, and the paths in `hbench`. No rule will know when a whole function may take a buffer out of its owner, how a
loop has to look for the compiler to drop checks, why an `unsafe` call is right, or what differs between the two languages and test environments.
