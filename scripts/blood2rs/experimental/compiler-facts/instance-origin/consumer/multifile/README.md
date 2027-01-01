# Exact original multi-file generated Rust probes (v0.1.25)

These are **small, unchanged emitter outputs**, not a hand-written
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
  bytes remained pinned. Later the same-input pure original test also ran
  successfully (see paired receipt below).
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
  remains preserved. The original Blood same-input test subsequently
  passed separately (see paired receipt below).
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
reproduction using the same Cargo registry. The tool stages an exact committed source snapshot, appends only the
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
with the real locked Heme runtime; [run 53117612216](https://github.com/mkusaka/heme/actions/runs/53117612216)
actually passed both CI jobs and the 180-check startup Rust test, with
exact generated/test-crate hashes and real runtime artifact. The same
original-source 180-assertion comparison subsequently ran in pinned
stock Blood native: 1/1 actual uncached test, tier Pure, no process,
output, host registration or app launch. The original static proof
also retained both compiler allocation-budget contracts (0); this is
not a dynamic Blood allocation measurement. Explicit constructor values
are intentional; no claim of omitted-field defaults.


## Actual original Blood / generated Rust same-input comparison

The original 16 proof-card and 110 view-mode inputs were also executed
with the pinned stock Blood native test engine. The independent source
review reconstructed all 688 source files (four original source files:
five selected declarations, 681 pinned std files, and only the separate
synthetic test/package/workspace). Unselected bytes were masked solely
in the pure verification slice; original declaration coordinates and
selected bytes remained exact. The first reader request for five files
refused a type-only file with no semantic bodies (exit 1). A separate
retry requesting the three function-bearing files left the identical
complete dependency workspace intact. Its original structural gate
accepted all three scoped reports, including 236 actual direct call /
assert spans and 208 actual checked Eq operations with 306 evidence
rows, with no unresolved extra call. The type-only new Contract rows
were not fabricated.

The actual stock native receipt identified the exact two synthetic
test IDs (7:5 / 7:6), each **Pure**, 2/2 passed, uncached, no process or
host execution. Dedicated CI [run 53117612216](https://github.com/mkusaka/heme/actions/runs/53117612216)
independently built and executed both unedited generated Rust snapshots
against the actual locked runtime, 2/2 passed for the same 126 inputs /
236 assertions. The exact merged paired receipt SHA-256 is
`d517da7ee3ec6ac97013af990ce822b65b16be2347b27588fba9e1e77d6bce87`.
Source review `e747b8ac477c0cea5e19512474d5ff9375105c22038651b7c93a4d2c693117ad`,
actual static gate `6b6b4f90f100f356650e193b42dde59d40b8e6c803877e27e83b4c265842b57d`,
actual original native receipt `392160e7788f453c22a69588e52f76fd59f21ff22a7d25ce53a31ba99ba763d5`.
These are synthetic comparison tests over the unchanged original functions,
not execution of the upstream authored test suite or universal equivalence.

`verify_multifile_paired_actual_receipts.py` is a read-only verifier
of the exact historical cohort; provide the recorded input receipts
explicitly. It independently rebuilds the shared original and Rust
test text from the pinned case files and verifies both exact run records.
The original raw test/normal reports and operator logs are not committed.
Use the [independent source/actual test recipe](original-verifier/README.md) for a fresh isolated
measurement rather than editing historical receipt pins.

The separate `prepare_startup_blood_source.py` source recipe stages
the exact startup original enum and two functions, with all constructor
fields explicit, and the same 180 synthetic cases. This source-only
686-file fixture and its three syntax projections were actually prepared
successfully, and the exact original source then ran natively, 1/1
uncached Pure, matching the generated Rust's same 180 synthetic assertions.
Independent source review SHA-256
`0143e143980d72959d0e05f474ad0392a679b5156c477e0d7e28cf39fccc8942`;
actual original static gate
`43e616abef20f5fbd6b0fb01289a2fa25b13f25baa040fc5d3773ec91716ba99`;
actual original native receipt
`8986a623760d2d281a7f7fe5cfd4ac8be7883d750ffa9e7defdf7515c84e2e12`.
The Rust comparison was repeated in the successful
[run 53120660339](https://github.com/mkusaka/heme/actions/runs/53120660339).
Original test selection, source spans, actual checked arguments and
post-execution tier were independently verified. The original
raw reports remain separate from this public source recipe.


## Next original preset roots and onboarding declaration closure

Two further source scopes were actually audited and emitted, with exact
independent target admission and no source or Rust edits. The Glass root
closure has three declarations and the Accent root closure has five.
Their original Surface-derived input corpora include every actual written
alias, distinct ASCII case/trim variants, negative cases, and each helper.
Glass has 110 parser cases and 12 variant-to-ID checks (122 assertions).
Accent has 35 parser cases, 8 direct index checks and 4 name checks
(47 assertions). The two unchanged generated snapshots and exact source
case manifests are pinned here for the real locked Rust runtime CI.
The real locked-runtime [CI run 53125197817](https://github.com/mkusaka/heme/actions/runs/53125197817)
passed both generated Glass tests and both generated Accent tests,
with the exact unchanged generated/test crate hashes. Pinned stock
Blood native subsequently passed the matching two Glass and two Accent
synthetic source tests, all four Pure, uncached, with the identical
case manifest bytes and all **169 same-input assertions**. The first
Glass fixture list was refused because `\f` is not a valid Blood
escape; the separate corrected synthetic test spells the same FF byte
`\x0c` (18 Glass and 5 Accent spellings). All 684 non-test files in
each 685-file fixture and the shared cases remained unchanged. The
independent static gates bound actual typed/checked call arguments and
assertions; the observed generated Eq stub was retained as metadata
only, not a checked method proof. See [the paired measurements](preset-paired-actual.json)
for exact source plan, static/native/test and CI digests. The separate
[portable original preset source/verification recipe](preset-verifier/README.md)
reconstructs both exact corrected fixtures from the pinned committed
sources and independently replays the historical static/native receipt
checks; original raw reports are not embedded. No host or application
was launched, and no general runtime equivalence is claimed.

The previous actual `CliOptions` sibling-private constant-default refusal
was resolved with the separate exact v4 cumulative emitter patch from
the recovered v26 base. The first v3 official check/build passed but
reproduced the exact refusal. v4 keeps const checked empty-ownership
authority separate from ordinary function/test bodies, requires the
actual one-hop Contract slot plus unique source item anchor,
physical source path/literal, exact compiler ID/signature and one-op
typed/checked u64 proof. It does not synthesize a parent or make a
name-only sibling-private lookup. Stock check accepted 401 defs with
0 diagnostics; the old five emitted snapshots were byte-identical.

The actual `cli_open_onboarding` audit now emitted precisely the 10
independently admitted declarations (including all referenced nominal
types and the original seed constant). Unedited `onboarding.generated.rs`
compiled as a Rust library, SHA-256
`4d89b866d41b4dc5ebbde4d0084fe1dac276ecd6603384951aa7ff50556d18b7`,
with pinned Rust 1.100.1. This does not yet claim the separate
same-input 53-default/265-assertion original comparison or entire CLI
conversion. `parse_cli` now stops at the real checked ownership
refusal for `args[i]` borrowed text, rather than the prior missing type
or constant-default refusal. Existing unsupported enum omitted-field
construction, icon non-Copy indexing and host/provider boundaries remain.

## Actual pre-host CLI text and the same-input onboarding tests

The scalar constant continuation in
[static-text-constant-v5-r2.patch](static-text-constant-v5-r2.patch)
uses the same recovered v26 source base as the previous cumulative
recipes. Its immutable source manifest deliberately describes the source
candidate before compilation. The first v5 actual native emitter
successfully emitted the original `CLI_USAGE` but incorrectly admitted
a synthetic mutation of its Access authority
(`facts_complete=false`). That is a real rejected candidate, not a
successful proof. The separate v5-r2 correction requires the unique
matched complete concrete Access, source-anchored Contract identity,
and the exactly matching typed/checked one-op scalar Const body and
empty-ownership proof, for both text and u64 constants. It retains the
ordinary caller gates. In the corrected actual run, official stock
check accepted 403 definitions without diagnostics, native build
succeeded, and all six earlier generated outputs were byte-identical.
All sixteen mutated-actual-facts controls refused normally without
Rust output, including the previously incorrectly accepted mutation.

See the [exact actual measurements](v5-r2-static-text-literal-public-observed.json)
and [guarded reconstruction recipe](V5_R2_STATIC_TEXT_REPRODUCTION_NOTE.md).

The corrected single-root `CLI_USAGE` emission was unedited, compiled
with pinned Rust 1.100.1, and an independent exact-bytes comparison
passed against all 8,022 UTF-8 bytes / 8,017 Unicode scalar values of
the original compiler-checked source literal. The expected file is the
original token interior, not extracted from the generated Rust. This is
a static constant comparison, not execution of the original app's
help path. See the immutable
[generated snapshot](cli_usage.generated.rs) and
[original literal bytes](cli-usage-expected.txt).

The exact onboarding pure verification fixture retained ten selected
original declarations (eight nominal), their source byte coordinates,
and the five separately authored comparison tests. Stock Blood native
accepted all five, each Pure and uncached, on 265 assertions (each of
the 53 actual default fields under five conditions including the
maximum u64 page). The original type-only reader request first
refused with no semantic bodies; a separate version appended six
unused scalar receipt anchors at the ends of those files, retaining
all original declaration and test bytes. The subsequent nine-file
normal reader and Surface output independently verified the actual
const/nominal Contracts, all 53 default DAG entries for all five
constructors, and four actual root mutating calls.

The corrected v5-r2 emitter's actual audit selected exactly those ten
original declarations and five authored test roots, with no anchor
emission or diagnostics. Actual unedited generated Rust
[onboarding_authored.generated.rs](onboarding_authored.generated.rs)
contains the same five authored test bodies and all 265 assertions.
Pinned Rust 1.100.1 with Clang/mold compiled it as a test crate, listed
exactly the five tests, and passed 5/5. No substitute runtime, handwritten
Rust default constructor or extra Rust test harness was used for this
cohort. Raw original native receipt SHA-256
`2c28fcc447b9fb2d6f05321f16603ee0f275030b109a09f4c897413a66d73775`;
independent actual same-fixture static gate
`9352b0148ff6e4b9610cbb8f773655c5b414bc9459bc5e00e780e41a21187da2`;
actual emitted-test receipt
`a0a1d7972574add8908eb1df1ed4a197e88137236c5e508a909e30b071f96b62`.
The separate case manifest is [onboarding-cases.json](onboarding-cases.json).

The branch CI now also rechecks the exact help bytes and the unedited
authored onboarding test crate alongside the five previous sample
test crates using the actual locked Heme runtime build. The previous
five test-crate digests are unchanged; this is not a replacement
runtime or a replay of the original Blood tests in CI. Together the
original-vs-generated pure comparisons cover 850 assertions across
12 original and 12 generated tests (excluding the separate help
literal byte comparison). They do not establish complete CLI,
application or host equivalence.

Actual branch [CI run 53129899073](https://github.com/mkusaka/heme/actions/runs/53129899073)
passed both jobs, including all 13 exact generated Rust tests in seven
crates and the five earlier byte-identical test crates. See the curated
[path-neutral actual CI measurement](runtime-samples-observed-53129899073.json).

## Restartable original CLI frontier

The [exact next-capture plan](remaining-static-cli-capture-plan.json)
is derived from the independent actual depth-three original-source
Contract/reference walk, not names guessed from source text. For
`parse_cli`, 41 local Contracts are known, of which 21 were independently
accepted in these scoped structural gates; 23 additional exact local
source anchors remain uncaptured, in four source files. Three references
at the depth limit were not followed; 21 std source-reference rows are
source anchors, not checked body proofs. The separate proof-settings-page
graph still has 12 missing local anchors in six files, with no assertion
of full enum or application closure. These numbers refer to the frozen
prior static capture, not new Rust emission.

Next, restrict an actual R3b normal/Surface request to those four original
files on the same immutable original checkout and lock projection.
Revalidate selected owner/Contract/typed/checked graphs, byte-exact
source coordinates and actual call/evidence identities, keep unrelated
whole-file refusal separate, and only then extend the exact root
consumer manifest; if a type-only file has no semantic facts, record
that refusal separately. Use the checked borrowed-local scope result
and its mutation controls before attempting `parse_cli` again. Never
replace the original CLI with a handcrafted equivalent or execute an
unknown host/provider path.

The separate [independent scoped release accounting](scoped-original-release-observed.json)
rechecked the actual declaration identities and source-anchor bytes, all
seven exact CI crate hashes and the observed successful runtime job.
Twenty-four distinct original declarations were emitted in these
incremental scopes (deduplicated; no addition to historical broader
counts). Onboarding added authored comparison tests, not ten new
original declarations a second time. The 850 paired assertions and
12 original/12 generated tests exclude the separate help-byte test and
any synthetic provider or checked-loan fixture.

## Checked borrowed local text and separately authored pure rule fixture

The optional [local-text-loan v6 patch and actual reproduction recipe](local-text-loan/README.md)
apply only to the exact corrected v5-r2 source (seven preimages).
Official stock check accepted 418 definitions, zero diagnostics; the
native emitter built; all prior seven generated outputs stayed byte
identical; all 16 preceding scalar proof mutation controls and 10 new
loan/Access controls refused normally. The original `parse_cli` audit
removed the actual previous indexed local borrow refusal
(14338..14345), but still refused the later direct transient indexed
argument and two-failure default (16893..16904 and 16875..16910).
No entire original parser Rust was written or executed.

The same generic loan rule is now separately verified by an actual
synthetic pure fixture and exact independently decoded four-product
closed root cone. Original Blood native Pure uncached 1/1 and actual
unmodified generated Rust authored test 1/1 passed using empty, spaced,
and Unicode source inputs and an explicitly copied owned return after
the lender scope. This demonstrates the supported loan rule, not an
additional original-code conversion count. See the exact
[generated authored fixture](local_text_loan_authored.generated.rs),
[actual receipt metrics](local-text-loan/actual-metrics.json),
and [source reconstruction and proof recipe](local-text-loan/README.md).
The locked-runtime CI separately repeats that unchanged authored test
without a synthetic Rust replacement body.

The [portable onboarding verifier](onboarding-verifier/README.md)
independently reassembled both exact 692-file source revisions and
rechecked the actual same-input original/generated pair (all 265
assertion values and default field paths), including the separately
observed Rust CI crate. Its six generated-source mutation controls
refused. Raw compiler reports and executables are not embedded; see the
explicit independent receipt inputs and actual historical replay scope.

## Narrow transient fallible text view (consumer v7-r5b)

The separate [v7-r5b actual results and source reproduction](transient-fallible-view/README.md)
retain the previous checked-loan and original CLI cohorts unchanged.
Official stock check 429/0, actual native build and eight previous
generated byte parities passed. The original parser audit moved to the
next constant fallback (index [17059,17070)); whole original parser
emission remains refused. Eight targeted proof controls rejected
normally at the intended new boundary. The independently admitted
11-product synthetic pure same-rule fixture has actual stock Blood
native Pure 1/1, uncached, 25 cases/101 source assertions and actual
unedited [generated root](transient_parse_next.generated.rs). The
separate exact same-case Rust oracle uses the real locked runtime;
the branch CI records its Rust execution separately. The prior
[eight-sample CI](runtime-samples-observed-53132368109.json) succeeded
with 14 tests and is retained as historical evidence. These additional
synthetic fixtures are not original-code declaration counts.

## Streaming native facts importer (optional v8 performance patch)

The [separate performance source recipe](streaming-facts-import/README.md)
applies only to the exact accepted v7-r5b seven-file source. It borrows
existing JSON fields and UTF-8 bytes, streams the dominant expressions and
calls tables through the original validation, and indexes exact detached
checked graph uses without introducing conversion authority. Actual same-cap
three-pair comparisons preserved every generated and audit byte for an
original 50-root scope; median audit/generation took 2.009/2.028 seconds
instead of 4.011/3.564 and sampled peak RSS fell about 42%.
At 2048 MiB two formerly arena-exhausted same-input original manifests
completed ordinary audits (271 distinct rows, 16 audit-positive, 255
distinct source diagnostic roots); two isolated original structs actually
generated unedited Rust and compiled as libraries. Both versions still
trapped at 1536 MiB on those two large inputs. See the exact
[actual results](streaming-facts-import/actual-metrics.json) and
[15-control CLI parity reproduction](streaming-facts-import/REGRESSION.md).
These observations do not change previous original-coverage totals,
authorize unsupported semantics, or establish full-application/host
equivalence. The normal Stage is unchanged.

## Semantic index capacity hints (optional allocation follow-up)

The [capacity-only follow-up](semantic-index-capacity/README.md) applies to
the exact streaming v1 seven-file source. Actual same-environment AS2048
paired giant inputs preserved the entire prior v1 audit bytes and JSON,
while sampled peak RSS fell 10.81% and 10.92%, respectively. One audit
improved 32.131 -> 23.709 seconds; the other took 29.164 -> 29.961 seconds.
These are single pairs, not a universal speed claim. Both still trapped
at AS1536. All 15 synthetic actual CLI controls plus original (42 calls)
passed, and separate [candidate CI](https://github.com/mkusaka/heme/actions/runs/53185288025)
actually compiled both previous clean original struct libraries using the
exact Rust 1.100.1 toolchain; no new coverage/runtime is asserted.

## Bounded facts read-capacity hint (optional allocation follow-up)

The [bounded regular-file size hint](facts-read-capacity-hint/README.md)
applies only to the exact semantic-index-capacity seven-file source.
The same complete read-through-EOF, UTF-8, source/report hash and typed
identity checks remain authoritative; metadata is neither identity nor
a truncation limit. See the separate reproducible measurements and tests
in that guide. The normal native Stage remains unchanged.
