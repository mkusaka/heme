# Original Glass and Accent preset comparison

Optional Linux x86-64 development verification for exactly the pinned
Switchblade v0.1.25 original GlassPreset/AccentPreset declarations.
This is a same-input fixture comparison, not an app launch, GUI, FFI,
host-services, or full-application proof.

The historical tests exercised 122 Glass assertions (29 original aliases,
65 ASCII case/trim cases, 16 misses, and 12 numeric IDs) and 47 Accent
assertions (5 aliases, 15 transformed cases, 15 misses, 8 indices and
4 display names). All four original Blood native tests passed uncached
at Pure tier without process or output. See actual-metrics.json for
the exact source, compiler, receipt and proof digests. The generated
Rust counterpart is separate; the shared case JSON remained unchanged.
Static budget observations are not dynamic allocator measurements.

## Source-only reconstruction

The plans contain exact hashes, source byte ranges and synthetic
authored case order, not original source blobs or compiler reports.
The first uncorrected Glass fixture was refused during selection-only
load: JSON form-feed spelling is not a Blood escape. The correction
changed only 18 Glass and 5 Accent synthetic literal spellings to
the supported hex escape (the same U+000C input). Original code and
JSON test values were unchanged.

Using the supplied exact existing Git repositories and tools:

    python3 -B prepare_presets.py glass --switchblade "$switchblade_source" \
      --blood-source "$blood_source" --git "$git_binary" \
      --git-sha "$git_sha" --out "$fresh_glass_prepared"
    python3 -B prepare_presets.py accent --switchblade "$switchblade_source" \
      --blood-source "$blood_source" --git "$git_binary" \
      --git-sha "$git_sha" --out "$fresh_accent_prepared"

The recipe preserves original source ranges and line coordinates by
masking unselected bytes with spaces. Both prepared plans and all four
non-stdlib fixture source files per fixture were independently reproduced
byte-for-byte. No compiler or tests were run during reproduction.

## Optional guarded fixture development verification

Use the exact reviewed local tool hashes in run_preset_actual.py.
No tool downloads or substitutions. The --help commands take explicit
canonical local executable/source/prepared/output paths, including both
actual LLVM library search directories. The scope marker is a runner
preflight, not authorization. Actual execution requires authorized pure
fixture scope, a new private output and offline resource guards.

    B2R_PRESET_ACTUAL_GO="approved-$kind-facts-$source_plan_sha" \
      python3 -B run_preset_actual.py "$kind" facts "${tool_args[@]}"

The facts phase is selection-only stock test listing, independent syntax
parsing twice and normal two-file static extraction. No selected code
execution. The independent static gate requires actual command/receipt
SHA pairs for blood-list, syntax-original, syntax-tests and normal,
actual materialization receipt SHA, actual runner path/hash and fresh
gate output. Run verify_preset_actual.py --help for exact flags.

The static gate validates exact original source/Contract anchors, packed
Types, typed/checked graph and ownership, source-aligned call input and
assertion identity. It retains the actual generated Eq stub and typed
unanchored method graph as metadata only (not a checked authored method).
It refuses unknown/missing/extra observations. Implicit assertion service
references remain explicit.

Only an accepted same-fixture independent static receipt permits native:

    B2R_PRESET_ACTUAL_GO="approved-$kind-native-$source_plan_sha" \
      python3 -B run_preset_actual.py "$kind" native "${tool_args[@]}" \
      --static-gate "$accepted_gate" --static-gate-sha "$accepted_gate_sha"

## Historical read-only replay

The source package includes no historical raw data, compiler binaries or
private source paths. Existing historical raw reports, exact observed
command/receipt files, original tool/source path identities and matching
original runner source are explicit required inputs. Digests appear in
actual-metrics.json. Do not rewrite historical receipts for path changes.

Run verify_preset_actual.py with the exact historical inputs, then
verify_preset_native_receipt.py --help identifies additional explicit
native command/receipt SHA pins. Both historical static receipts and both
native-result receipts were independently replayed byte-for-byte using
this portable verifier. No new compiler or test execution occurred in
those read-only replays.
