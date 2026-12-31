# Compiler-informed emitter experiment (hbench, Blood v0.0.28)

This is the archived compiler-facts proof of concept, intentionally not wired
into `gen.py`, the release updater, Cargo, or CI. The companion
[Blood-side reader](README.md) produces the report consumed by this experiment.
The existing generator is changed only inside an isolated historical Heme
candidate by applying `emitter.patch`. Nothing here changes the current port's
runtime, normal generation or default build.

## Reproduce

The experiment targets exactly the reviewed Blood revision
`c3b7430d145ebedb7248e0b92a86780d14c8c211` (v0.0.28) and historical Heme
commit `9edbcad9bead40bde093dc797b506068af7b6e1f2cc4c9a1d179e71fc1f02153`.
That Heme commit must exist in the supplied Git checkout. It need not be the
checkout's current HEAD; the script clones it to a separate run directory and
selects the historical revision there. Do not apply the patch to newer Heme
revisions or reuse the experiment's outputs as current release artifacts.
The pin is deliberately older than later hbench telemetry-test fixes.

Requirements: Git, Bash, Python 3.11+, tar, patch, a verified official Blood
v0.0.28 installation and the separate instrumented reader from the companion
instructions. Use a writable filesystem with enough space and an absolute,
new run directory outside the Heme and Blood checkouts. Run the reader build
and generation consecutively; the compiler self-build previously used nearly
5 GiB of RAM. The original release binary must be distinct from the reader.

The official Blood layout is `BLOOD_DIR/toolchain/blood` plus the clean pinned
Git checkout in `BLOOD_DIR/src` or `BLOOD_DIR/pinned`. Use Heme's pinned
`scripts/build-blood.sh` when obtaining the official release. Follow the
[reader instructions](README.md) first to produce the report; for example,
with `/tmp/facts.json` already exported against that same Blood checkout:

```sh
# From the current Heme repository root:
export BLOOD_DIR=/absolute/path/to/verified/.blood
bash scripts/blood2rs/experimental/compiler-facts/reproduce.sh "$PWD" /tmp/facts.json /tmp/hbench-compiler-facts
```

The wrapper checks the fixed Blood source revision, report schema and source
digest, and byte integrity of the preserved inputs. It isolates the cache and
historical Heme checkout, then runs the two original reproduction scripts.
It does not download anything or silently build the instrumented reader.
The report's adapter patch digest must match the included Blood patch. The
wrapper checks that a reader digest is present, but it cannot authenticate the
reader's executable without it; run the companion `verify.py --exporter` check
on a freshly generated report first. For an ordinary complete Heme clone,
the historical commit is already in its history. In a shallow clone, fetch
that commit explicitly (read-only from GitHub; no checkout change) before the
experiment:

```sh
git fetch --no-tags origin 9edbcad9bead40bde093dc797b506068af7b6e1f2cc4c9a1d179e71fc1f02153
```

To reuse already-generated **verified** deriver output and avoid another derive,
use the original script directly. The Heme argument must then have its HEAD at
the historical pin, and the expansions must come from the same clean pinned
Blood checkout via `prepare-derive.sh`:

```sh
bash run-generation.sh /abs/pinned-heme /tmp/facts.json /abs/derive/expanded /tmp/new-generation
```

Run this command from the experiment directory with `BLOOD_DIR` set. If
regenerating the derivations separately in a new disposable directory, run
`bash prepare-derive.sh /abs/pinned-heme /tmp/derive` first.

The original generation runner performs all of the following and fails on
inconsistent output:

1. Exports the pinned Heme tree into separate old and candidate directories.
2. Runs ordinary generation, applies the existing manual edits, then runs the
   patched emitter with the compiler facts. The checked call sites bypass only
   the reviewed Rational legacy patch when the expected postimage already
   exists; it may not repair failed checked-call translation.
3. Compares all generated files and their diagnostics. The Rust crate remains
   the existing one; the candidate receives only matching generator-owned files.
4. Changes the real report's Rational.parse return type to bool and checks that
   generation fails with a mismatch and does not emit baseline.rs.
5. Runs the patched emitter again with the experimental option unset and checks
   byte equality with ordinary generation.

Inspect `generation/generation-comparison.json`, `generation/{old,new,opt-out}.log`,
`generation/rejected.log`, and both `generation/raw/*/messages.txt`. No need to
change the working repository. The wrapper also executes the adapter unit
tests, including the fixed-pin refusal.

After successful reproduction, the isolated historical candidate may be
compiled with the official Rust toolchain if desired:

```sh
cd /tmp/hbench-compiler-facts/generation/candidate
cargo test --locked -p heme-bench -- --test-threads=1
```

This builds the historical version, not current Heme, and on restricted Linux
may reproduce its two preexisting RSS/hook assertions described below.

## Previous verification and limits

The four files listed in `emitter.sha256` are byte-for-byte copies of the final
delivered PoC bundle (archive SHA-256
`7626207505b8139a65208603927ee90f027129510a270371a88d2962c1dab108`).
The previously executed pinned reproduction, with the strict compiler reader,
had these results on Linux x86-64:

- 57 checked calls and 11 bodies were exported; the emitter used the five
  reviewed Rational call sites. The compiler provided resolved names, UTF-8
  spans, types, errors, access modes, transient/non-lent evidence and owner
  drop positions. A Blood view alone is not a Rust move.
- 8 generator diagnostics became 0; 21 unrelated standard-library signature
  warnings remained. Only the raw parse line changed, to `Rational::parse(&s)`.
  All 22 generator-owned Rust files matched the old patched checked-in crate
  byte for byte. All 27 files from the opt-out path matched ordinary generation.
  Contradictory input stopped generation; the legacy edit could not rescue it.
- 25 Python tests passed (9 parser, 9 updater, 7 new adapter). The exact
  regression threshold test's 34 cases and 15 separate reference CLI cases
  passed, as did the 135 live and 135 recorded conformance cases.
- The historical full Rust test run retained two failures on that restricted
  host: 73/74 library and 18/19 integration CLI tests. Both reproduced on
  unmodified historical Heme, and the observed telemetry and hook behavior
  matched the native Blood reference. Later test fixes are not part of this
  experiment's pinned baseline; neither full green tests nor new benchmark
  results are claimed here.

This proves a narrow compiler-informed adapter, not automatic translation of
Blood's general Rational library or arbitrary ownership. Rust's existing
handwritten positive finite decimal subset remains and its numeric domain
contract is not proved by the compiler facts. Generic and indirect calls,
FFI, arbitrary aliasing and mutation, other packages, and the release updater
are outside the experiment. Advancing the pinned revision requires review of
the source, ownership and adapter contracts. The experiment wrapper's
integration into the repository is separate from that prior measured run.
