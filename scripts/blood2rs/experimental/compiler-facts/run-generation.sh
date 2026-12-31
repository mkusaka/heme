#!/usr/bin/env bash
# Reproduce the original and compiler-informed generator in new isolated copies.
# Usage:
#   BLOOD_DIR=<directory containing pinned/ (or src/) and toolchain/blood> \
#     ./run-generation.sh <clean heme git checkout> <facts.json> <compiler-derived expansions> <new output dir>
# Run only after build-reader.sh/export.py and prepare-derive.sh from the same bundle.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
heme=$(cd "$1" && pwd)
facts=$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve())' "$2")
expanded=$(cd "$3" && pwd)
out=$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve())' "$4")
pin=9edbcad9bead40bde093dc797b506068af7b6e1f2cc4c9a1d179e71fc1f02153
[ "$(git -C "$heme" rev-parse HEAD)" = "$pin" ] || { echo "expected Heme $pin" >&2; exit 1; }
[ -n "${BLOOD_DIR:-}" ] || { echo "BLOOD_DIR is required" >&2; exit 1; }
[ ! -e "$out" ] || { echo "use a new output directory" >&2; exit 1; }
mkdir -p "$out"/{old,candidate}
git -C "$heme" archive "$pin" | tar -x -C "$out/old"
git -C "$heme" archive "$pin" | tar -x -C "$out/candidate"
cp "$facts" "$out/facts.json"
cp -a "$expanded" "$out/expanded"
# Copy the verified generated expansions, not stale translated Rust.
export B2R_EXPANDED="$out/expanded" B2R_MADE="$out" B2R_JOBS=1
export BLOOD_JOBS=1 BLOOD_THREADS=1 BLOOD_QUERY_CACHE_MB=256
# derive.py compares mtime; the expansion was generated from exactly this pin.
find "$B2R_EXPANDED" -type f -exec touch {} +
unset B2R_FACTS B2R_OUTSIDE
git -C "$out/candidate" init -q
git -C "$out/candidate" apply "$here/emitter.patch"
mkdir -p "$out/raw" "$out/patched"
run_generation() {
    local repo=$1 name=$2
    ( time -p B2R_WORK="$out/$name-work" B2R_CACHE="$out/$name-cache" \
        python3 "$repo/scripts/blood2rs/gen.py" hbench "$out/raw/$name" ) \
        > "$out/$name.log" 2>&1
}
run_generation "$out/old" old
cp -a "$out/raw/old" "$out/patched/old"
python3 "$out/old/scripts/blood2rs/edits.py" apply hbench "$out/patched/old" >"$out/old-apply.log" 2>&1
export B2R_FACTS="$out/facts.json"
run_generation "$out/candidate" new
cp -a "$out/raw/new" "$out/patched/new"
python3 "$out/candidate/scripts/blood2rs/edits.py" apply hbench "$out/patched/new" >"$out/new-apply.log" 2>&1
python3 "$here/compare_generation.py" "$out/raw/old" "$out/raw/new" "$out/patched/old" "$out/patched/new" \
    --checked-crate "$out/candidate/crates/heme-bench/src" > "$out/generation-comparison.json"
# Verify the opt-in path refuses contradictory compiler call facts. Keep source/pin hashes valid.
python3 - "$out/facts.json" "$out/bad-facts.json" <<'PYCODE'
import json, sys
from pathlib import Path
facts = json.loads(Path(sys.argv[1]).read_text())
row = next(r for r in facts["calls"] if r["callee"] == "rational.Rational.parse")
row["result"] = "bool"
Path(sys.argv[2]).write_text(json.dumps(facts))
PYCODE
export B2R_FACTS="$out/bad-facts.json"
if B2R_WORK="$out/new-work" B2R_CACHE="$out/new-cache" \
    python3 "$out/candidate/scripts/blood2rs/gen.py" hbench "$out/raw/rejected" > "$out/rejected.log" 2>&1; then
    echo "failure: contradictory compiler facts accepted" >&2; exit 1
fi
grep -E 'Blood facts:.*(mismatch|disagrees)' "$out/rejected.log"
test ! -e "$out/raw/rejected/baseline.rs"
# Copy only generator-owned files into the isolated candidate, and only after all matches above.
python3 - "$out/patched/new" "$out/candidate/crates/heme-bench/src" <<'PYCODE'
from pathlib import Path
import shutil, sys
source, dest = map(Path, sys.argv[1:])
for file in source.rglob("*.rs"):
    if file.name == "mods.rs":
        continue
    path = dest / file.relative_to(source)
    if not path.is_file() or path.read_bytes() != file.read_bytes():
        raise SystemExit(f"changed or unregistered Rust file; review: {path}")
    assert file.read_text().startswith("//! `"), file
    shutil.copyfile(file, path)
PYCODE
unset B2R_FACTS
B2R_WORK="$out/new-work" B2R_CACHE="$out/new-cache" \
    python3 "$out/candidate/scripts/blood2rs/gen.py" hbench "$out/raw/opt-out" > "$out/opt-out.log" 2>&1
diff -qr "$out/raw/old" "$out/raw/opt-out"
echo "Generated and checked candidate in $out/candidate"

