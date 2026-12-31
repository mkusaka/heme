#!/usr/bin/env bash
# Real reproducible v2.1 Spring evidence using exact source and v2 baseline.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
if [ "$#" -ne 5 ]; then
    echo "usage: $0 PINNED_BLOOD PINNED_SWITCHBLADE V21_READER NEW_WORK_DIR V2_BASELINE_EVIDENCE" >&2;exit 2
fi
blood_src=$(cd "$1" && pwd)
switch_src=$(cd "$2" && pwd)
reader=$(realpath "$3")
out=$(realpath -m "$4")
baseline=$(cd "$5" && pwd)
patch="$here/compiler-v2.1.patch"
blood_pin=c3b7430d145ebedb7248e0b92a86780d14c8c211
switch_pin=2398cb866bc79787ecbebb255540b96c3591e1c4
[ "$(git -C "$blood_src" rev-parse HEAD)" = "$blood_pin" ] &&
[ "$(git -C "$switch_src" rev-parse HEAD)" = "$switch_pin" ] ||
    { echo "unexpected source revision" >&2; exit 1; }
[ -x "$reader" ] && [ -f "$patch" ] && [ ! -e "$out" ] ||
    { echo "require reader, patch and fresh work dir" >&2; exit 1; }
for source in "$blood_src" "$switch_src"; do
    case "$out" in "$source"|"$source"/*) echo "output outside source trees required" >&2; exit 1;; esac
done
mkdir -p "$out/fixtures/spring/libs/ui" "$out/evidence"
spring="$out/fixtures/spring"
evidence="$out/evidence"
git -C "$blood_src" archive "$blood_pin" std | tar -x -C "$spring"
git -C "$spring" init -q
for f in motion motion_tokens spring motion_tests spring_tests; do
    git -C "$switch_src" show "$switch_pin:libs/ui/$f.blood" > "$spring/libs/ui/$f.blood"
done
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["std", "libs/ui"] }' > "$spring/workspace.blood"
printf '%s\n' 'Package { name: "ui", version: "0.1.0", caps: [] }' > "$spring/libs/ui/package.blood"
sha256sum "$patch" "$reader" "$spring/libs/ui/"*.blood > "$evidence/input-sha256.txt"
export BLOOD_THREADS=1 BLOOD_JOBS=1 BLOOD_QUERY_CACHE_MB=256
ulimit -v 3600000
run_one() {
    local file="$1" name="$2"; shift 2
    python3 -B "$here/run-v2.1.py" --checkout "$spring" --file "$file" \
        --reader "$reader" --patch "$patch" --out "$evidence/$name" --syntax | tee "$evidence/$name.log"
    python3 -B "$here/verify-v2.py" --checkout "$spring" --report "$evidence/$name/facts.json" "$@" >"$evidence/$name.summary.json"
}
run_one libs/ui/spring_tests.blood spring-tests --expect-sqrt --legacy-calls 99 --legacy-bodies 20
run_one libs/ui/spring.blood spring-prod --legacy-calls 78 --legacy-bodies 16
python3 -B "$here/verify-conditions-v2.1.py" --baseline "$baseline" --candidate "$evidence" >"$evidence/conditions-gate.json"
run_one libs/ui/motion.blood motion --legacy-calls 8 --legacy-bodies 4
run_one libs/ui/motion_tokens.blood motion_tokens --legacy-calls 0 --legacy-bodies 0
run_one libs/ui/motion_tests.blood motion_tests --legacy-calls 42 --legacy-bodies 7
echo "Real five-file v2.1 reader success; condition and previous graph facts gate pass."
