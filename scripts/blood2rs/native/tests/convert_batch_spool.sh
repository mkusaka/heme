#!/bin/bash
# Use the genuine first reader pair from a completed convert_entry.sh run.
# Only the extra envelope is fabricated, as a refusal control.
set -euo pipefail
if [ "$#" != 3 ]; then
    echo 'usage: convert_batch_spool.sh BLOOD2RS CONVERT-ENTRY-RESULT FRESH-DIRECTORY' >&2
    exit 2
fi
converter=$1
fixture=$2
work=$3
mkdir "$work"
workspace=$fixture/project
paired=$fixture/converted/.blood2rs
jq -cn --slurpfile facts "$paired/facts-0.json" --slurpfile syntax "$paired/syntax-0.json" '
    {kind: "facts", report: $facts[0]}, {kind: "syntax", report: $syntax[0]}, {kind: "unexpected", report: null}' > "$work/trailing.jsonl"
cat > "$work/trailing-reader" <<'SH'
#!/bin/bash
exec /bin/cat "$BLOOD2RS_TEST_TRAILING_BATCH"
SH
chmod +x "$work/trailing-reader"
export BLOOD2RS_TEST_TRAILING_BATCH="$work/trailing.jsonl"
export BLOOD2RS_PKG_CACHE="$fixture/empty-package-cache"
rc=0
BLOOD2RS_FACTS="$work/trailing-reader" "$converter" convert "$workspace" --route source --entry example.main --out "$work/refused" 2> "$work/stderr" || rc=$?
test "$rc" = 2
test ! -e "$work/refused/src/main.rs"
test ! -e "$work/refused/Cargo.toml"
grep -F 'unexpected trailing facts envelope' "$work/stderr"
