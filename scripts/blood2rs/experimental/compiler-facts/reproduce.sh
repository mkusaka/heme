#!/usr/bin/env bash
# Reproduce the historical hbench experiment without checking out another revision
# in the caller's Heme or Blood repository.
set -euo pipefail

if [ "$#" != 3 ]; then
    echo "Usage: BLOOD_DIR=/abs/path/to/.blood bash $0 <heme checkout> <facts.json> <new run directory>" >&2
    exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
heme=$(cd "$1" && pwd)
facts=$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve(strict=True))' "$2")
out=$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve())' "$3")
heme_pin=9edbcad9bead40bde093dc797b506068af7b6e1f2cc4c9a1d179e71fc1f02153
blood_pin=c3b7430d145ebedb7248e0b92a86780d14c8c211

[ -n "${BLOOD_DIR:-}" ] || { echo "BLOOD_DIR is required" >&2; exit 1; }
BLOOD_DIR=$(cd "$BLOOD_DIR" && pwd)
export BLOOD_DIR
src="$BLOOD_DIR/pinned"
if [ ! -d "$src" ]; then src="$BLOOD_DIR/src"; fi
src=$(cd "$src" && pwd)
[ "$(git -C "$src" rev-parse HEAD)" = "$blood_pin" ] || { echo "expected Blood $blood_pin" >&2; exit 1; }
[ -z "$(git -C "$src" status --porcelain --untracked-files=all)" ] || { echo "use a clean Blood checkout" >&2; exit 1; }
[ -x "$BLOOD_DIR/toolchain/blood" ] || { echo "use the verified official v0.0.28 release compiler at BLOOD_DIR/toolchain/blood" >&2; exit 1; }
git -C "$heme" cat-file -e "$heme_pin^{commit}" || { echo "obtain Heme $heme_pin in the supplied clone first" >&2; exit 1; }

# Check the immutable delivered inputs and source/facts identity before the expensive stages.
# The emitter will additionally check the typed calls, ownership, errors and actual arity.
python3 - "$here" "$src" "$facts" "$out" "$heme" "$BLOOD_DIR" "$blood_pin" <<'PY'
import hashlib
import json
from pathlib import Path
import sys

here, src, facts, out, heme, blood = map(Path, sys.argv[1:7])
src, heme, blood, out = (p.resolve() for p in (src, heme, blood, out))
if any(out.is_relative_to(root) for root in (src, heme, blood)):
    raise SystemExit("put the new run directory outside both source/toolchain trees")
if out.exists():
    raise SystemExit("use a new run directory")
for row in (here / "emitter.sha256").read_text().splitlines():
    expected, name = row.split(maxsplit=1)
    if hashlib.sha256((here / name).read_bytes()).hexdigest() != expected:
        raise SystemExit(f"experiment file has changed: {name}")
data = json.loads(facts.read_text())
source_hash = hashlib.sha256((src / "apps/bbench/baseline.blood").read_bytes()).hexdigest()
if data.get("version") != 1 or data.get("compiler_sha") != sys.argv[-1] or data.get("source_sha256") != source_hash:
    raise SystemExit("facts do not match the pinned compiler schema/source")
if data.get("adapter_patch_sha256") != hashlib.sha256((here / "compiler.patch").read_bytes()).hexdigest():
    raise SystemExit("facts do not match the included compiler adapter patch")
reader_digest = data.get("exporter_sha256", "")
if len(reader_digest) != 64 or any(c not in "0123456789abcdef" for c in reader_digest):
    raise SystemExit("facts are missing the reader executable digest")
PY

mkdir -m 700 "$out"
# Do not inherit generation output/cache overrides or use the instrumented compiler
# as the release deriver. Keep the original compiler cache untouched.
mkdir "$out/tmp" "$out/blood-cache"
export TMPDIR="$out/tmp" BLOOD_CACHE_DIR="$out/blood-cache"
export BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0
export BLOOD_JOBS=1 BLOOD_THREADS=1 BLOOD_QUERY_CACHE_MB=256
export PATH="$BLOOD_DIR/toolchain:$PATH"
unset B2R_FACTS B2R_OUTSIDE B2R_MADE B2R_EXPANDED B2R_WORK B2R_CACHE B2R_CRATES
git clone --no-hardlinks --no-checkout -- "$heme" "$out/heme"
git -C "$out/heme" checkout --detach "$heme_pin"
git -C "$out/heme" apply --check "$here/emitter.patch"
bash "$here/prepare-derive.sh" "$out/heme" "$out/derive"
bash "$here/run-generation.sh" "$out/heme" "$facts" "$out/derive/expanded" "$out/generation"
python3 "$out/generation/candidate/scripts/blood2rs/tests/test_blood_facts.py" -v
echo "Generation comparison: $out/generation/generation-comparison.json"
