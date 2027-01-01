#!/bin/bash
# Source from a real-facts smoke test; callers hold the shared heavy slot.
fixture_sha() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
prepare_checked_fixture() {
    local facts=$1 syntax=$2 work=$3 fixture=$4 ns=$5
    local rel=${fixture##*/} ws=$3/workspace rows package=${ns//_/-} app=$3/workspace
    mkdir "$work" "$ws"
    if [ "${6:-std}" = std ]; then
        app=$ws/app
        rel=app/$rel
        mkdir "$app"
        cp -R "${BLOOD_SRC:?set BLOOD_SRC to the pinned Blood source}/std" "$ws/std"
        printf 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }\n' > "$ws/workspace.blood"
    fi
    cp "$fixture" "$app/"
    printf 'Package { name: "%s", entry: "%s.main", caps: [] }\n' "$package" "$ns" > "$app/package.blood"
    git -C "$ws" init -q
    (
        cd "$app"
        blood check --offline --all-errors --db "$work/check-db"
        cd "$ws"
        "$syntax" "$rel" "$rel" > "$work/syntax.json"
        "$facts" "$ws" "$work/facts-db" --batch "$rel" > "$work/raw.jsonl"
    )
    jq -es '[.[] | select(.kind=="facts") | .report] | if length==1 then .[0] else error("expected one report") end' "$work/raw.jsonl" > "$work/facts.json"
    rows=$(cd "$ws"; find . \( -name .git -o -name .blood -o -name __pycache__ \) -prune -o \
        -type f \( -name '*.blood' -o -name package.lock \) -print0 | xargs -0 shasum -a 256 | \
        jq -RsSc 'split("\n") | map(select(length>0) | capture("^(?<value>[0-9a-f]{64})  \\./(?<key>.*)$")) | from_entries')
    jq -n --arg ws "$ws" --arg digest "$(printf %s "$rows" | shasum -a 256 | cut -d ' ' -f 1)" \
        --arg rel "$rel" --arg exporter "$(fixture_sha "$facts")" --arg st "$work/syntax.json" --arg ft "$work/facts.json" \
        --arg sh "$(fixture_sha "$work/syntax.json")" --arg fh "$(fixture_sha "$work/facts.json")" \
        '{version:1,workspace_root:$ws,workspace_sha256:$digest,exporter_sha256:$exporter,
          files:[{relative:$rel,source:($ws+"/"+$rel),syntax:$st,facts:$ft,syntax_sha256:$sh,facts_sha256:$fh}]}' > "$work/manifest.json"
}
