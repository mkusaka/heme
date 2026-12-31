#!/usr/bin/env bash
# Compile every declaration in a checked manifest, with actual Rust #[test]
# items from the real parser and checked test bodies. Never generate partial
# Rust if the complete requested closure still has diagnostics.
set -euo pipefail
if (( $# != 5 )); then echo 'usage: run_all_tests.sh NATIVE RUSTC MANIFEST PINNED_DEV_RUNTIME_RLIB_ROOT NEW_OUT' >&2;exit 2;fi
native="$(realpath "$1")"; rustc="$(realpath "$2")"; manifest="$(realpath "$3")"; runtime="$(realpath "$4")"
out="$5";mkdir "$out";out="$(realpath "$out")"
"$native" --audit "$manifest" "$out/audit.json" >"$out/audit.stdout" 2>"$out/audit.stderr"
python3 - "$manifest" "$out/audit.json" "$out/roots.txt" "$out/test-count.txt" <<'PY'
import json,sys,pathlib
m,a,rootfile,countfile=map(pathlib.Path,sys.argv[1:])
manifest=json.loads(m.read_text());audit=json.loads(a.read_text())
assert audit["emission_ok"] and not audit["diagnostics"] and len(audit["emitted"])==audit["all_declarations"]==len(audit["selected"])
roots=audit["requested_roots"]
assert all("\n" not in root for root in roots)
rootfile.write_text("\n".join(roots)+"\n")
count=0
for row in manifest["files"]:
 data=json.loads(pathlib.Path(row["syntax"]).read_text())
 count+=sum(d["kind"]=="test" for d in data["declarations"])
assert count>0
countfile.write_text(str(count)+"\n")
PY
mapfile -t roots < "$out/roots.txt"
"$native" --manifest "$manifest" "$out/generated.rs" "${roots[@]}" >"$out/native.stdout" 2>"$out/native.stderr"
mapfile -t math < <(find "$runtime" -name 'libheme_math-*.rlib' -print | sort)
mapfile -t rt < <(find "$runtime" -name 'libheme_rt-*.rlib' -print | sort)
if (( ${#math[@]} != 1 || ${#rt[@]} != 1 )); then echo 'expected unique pinned dev/unwind Heme math/rt rlibs' >&2;exit 2;fi
mapfile -t depdirs < <(find "$runtime" -name '*.rlib' -printf '%h\n' | sort -u)
args=();for d in "${depdirs[@]}"; do args+=(-L "dependency=$d");done
sha256sum "${math[0]}" "${rt[0]}" >"$out/runtime.sha256"
"$rustc" --edition=2024 -O --test --extern "heme_math=${math[0]}" --extern "heme_rt=${rt[0]}" "${args[@]}" "$out/generated.rs" -o "$out/tests" >"$out/rust-build.log" 2>&1
"$out/tests" --list >"$out/tests.list"
"$out/tests" --test-threads=1 | tee "$out/tests.log"
python3 - "$out/tests.list" "$out/tests.log" "$out/test-count.txt" <<'PY'
import pathlib,sys,re
listing,log,expected=[pathlib.Path(p).read_text() for p in sys.argv[1:]]
n=int(expected.strip())
assert sum(line.endswith(": test") for line in listing.splitlines())==n
assert re.search(rf"test result: ok\. {n} passed; 0 failed; 0 ignored;",log)
print(f"All {n} projected real upstream test items compiled and passed in Rust")
PY
if python3 - "$out/audit.json" <<'BUDGET'
import json,sys
raise SystemExit(0 if json.load(open(sys.argv[1])).get("test_budgets") else 1)
BUDGET
then
  python3 "$(dirname "$0")/verify_budget_identities.py" "$manifest" "$out/audit.json" "$out/generated.rs" "$out/tests.log" "$out/budget-identity.json"
fi
sha256sum "$out/generated.rs" "$out/tests.log"
