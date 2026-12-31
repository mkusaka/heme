#!/usr/bin/env bash
# Reproduce the schema-2 read on exact Switchblade sources and synthetic compiler probes.
set -u
here=$(cd "$(dirname "$0")" && pwd)
if [ "$#" -ne 4 ]; then
    echo "usage: $0 PINNED_BLOOD PINNED_SWITCHBLADE NATIVE_READER NEW_WORK_DIR" >&2; exit 2
fi
blood_src=$(cd "$1" && pwd)
switch_src=$(cd "$2" && pwd)
reader=$(realpath "$3")
out=$(realpath -m "$4")
patch="$here/compiler-v2.patch"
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
set -e
mkdir -p "$out/fixtures/spring/libs/ui" "$out/fixtures/probe/src" "$out/evidence"
spring="$out/fixtures/spring"
probe="$out/fixtures/probe"
evidence="$out/evidence"
for root in "$spring" "$probe"; do
    git -C "$blood_src" archive "$blood_pin" std | tar -x -C "$root"
    git -C "$root" init -q
done
for f in motion motion_tokens spring motion_tests spring_tests; do
    git -C "$switch_src" show "$switch_pin:libs/ui/$f.blood" > "$spring/libs/ui/$f.blood"
done
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["std", "libs/ui"] }' > "$spring/workspace.blood"
printf '%s\n' 'Package { name: "ui", version: "0.1.0", caps: [] }' > "$spring/libs/ui/package.blood"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["std", "src"] }' > "$probe/workspace.blood"
printf '%s\n' 'Package { name: "probe", version: "0.1.0", caps: [] }' > "$probe/src/package.blood"
cp "$here/fixtures-v2/"*.blood "$probe/src/"
sha256sum "$patch" "$reader" "$spring/libs/ui/"*.blood "$probe/src/"*.blood > "$evidence/input-sha256.txt"

export BLOOD_THREADS=1 BLOOD_JOBS=1 BLOOD_QUERY_CACHE_MB=256
ulimit -v 3600000
set +e
bad=0
run_one() {
    local root="$1" file="$2" name="$3"
    shift 3
    local target="$evidence/$name"
    echo "checking $name $file" >&2
    python3 -B "$here/run-v2.py" --checkout "$root" --file "$file" --reader "$reader" --patch "$patch" \
        --out "$target" --syntax >"$evidence/$name.log" 2>&1
    local rc=$?
    printf '%s\n' "$rc" >"$evidence/$name.wrap.exit"
    if ((rc != 0)); then bad=1; cat "$evidence/$name.log"; return; fi
    python3 -B "$here/verify-v2.py" --checkout "$root" --report "$target/facts.json" "$@" \
        >"$evidence/$name.summary.json" 2>"$evidence/$name.verify.stderr"
    rc=$?
    printf '%s\n' "$rc" >"$evidence/$name.verify.exit"
    if ((rc != 0)); then bad=1; fi
    cat "$evidence/$name.log"
}
run_one "$spring" libs/ui/spring_tests.blood spring-tests --expect-sqrt --legacy-calls 99 --legacy-bodies 20
run_one "$spring" libs/ui/spring.blood spring-prod --legacy-calls 78 --legacy-bodies 16
run_one "$probe" src/probe.blood probe --expect-sqrt
run_one "$probe" src/copy_probe.blood copy-probe
exit "$bad"
