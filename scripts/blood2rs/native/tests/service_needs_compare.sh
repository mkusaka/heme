#!/usr/bin/env bash
# Exercise the open service ABI from fresh compiler facts. Rust stand-ins here
# test the ABI only; this is not a concrete layer/provide conversion test.
set -euo pipefail
if (($# != 5)); then
    echo 'usage: service_needs_compare.sh HEAVY CONVERTER FACTS_READER SYNTAX_READER FRESH_DIR' >&2
    exit 2
fi
heavy=$1 converter=$2 facts=$3 syntax=$4 out=$5
mkdir "$out"
out=$(cd "$out" && pwd -P)
ws=$out/workspace
mkdir "$ws"
git init -q "$ws"
cat >"$ws/package.blood" <<'EOF'
Package { name: "service-needs", entry: "main", caps: [] }
EOF
cat >"$ws/main.blood" <<'EOF'
pub service Number { fn get(x: u64) -> u64; }
pub service Other { fn zero() -> u64; }
pub layer Increment: Number { fn get(x: u64) -> u64 { x + 1 } }
pub layer Base: Other { fn zero() -> u64 { 5 } }
pub fn calculate(x: u64) -> u64 needs { Number, Other } {
    Number.get(Number.get(x)) + Other.zero()
}
pub fn main() -> u8 {
    provide { Increment, Base } { if calculate(7) == 14 { 0 } else { 1 } }
}
EOF
(
    cd "$ws"
    "$heavy" blood build --offline --dev --db "$out/build-db" -o "$out/blood-program"
    "$heavy" "$out/blood-program"
    "$heavy" "$syntax" main.blood main.blood >"$out/syntax.json"
    "$heavy" "$facts" "$ws" "$out/facts-db" main.blood >"$out/facts.json"
)
sha() { shasum -a 256 "$@" | cut -d' ' -f1; }
workspace=$(printf '%s' "$(jq -cnS --arg s "$(sha "$ws/main.blood")" --arg p "$(sha "$ws/package.blood")" '{"main.blood":$s,"package.blood":$p}')" | sha)
manifest() {
    jq -n --arg w "$ws" --arg workspace "$workspace" --arg ex "$(sha "$facts")" \
        --arg sx "$(sha "$syntax")" --arg s "$out/syntax.json" --arg f "$1" \
        --arg fd "$(sha "$1")" --arg sd "$(sha "$out/syntax.json")" \
        '{version:1,workspace_root:$w,workspace_sha256:$workspace,exporter_sha256:$ex,syntax_exporter_sha256:$sx,
          files:[{relative:"main.blood",source:($w+"/main.blood"),syntax:$s,facts:$f,syntax_sha256:$sd,facts_sha256:$fd}]}'
}
manifest "$out/facts.json" >"$out/manifest.json"
rc=0
"$heavy" "$converter" --audit "$out/manifest.json" "$out/audit.json" calculate || rc=$?
test "$rc" -eq 1
jq -e '(.emitted|sort)==["Number","Other","calculate"] and .diagnostics==[] and .abstract_emission_ok and (.emission_ok|not) and .abstract_template_declarations==["calculate"]' "$out/audit.json" >/dev/null
"$heavy" "$converter" --abstract-manifest "$out/manifest.json" "$out/generated.rs" calculate
cat >"$out/oracle.rs" <<'EOF'
#[path = "generated.rs"] mod generated;
struct Increment;
impl generated::Number for Increment {
    fn get(&mut self, x: u64) -> u64 { x + 1 }
}
struct Base;
impl generated::Other for Base {
    fn zero(&mut self) -> u64 { 5 }
}
fn main() { assert_eq!(generated::calculate(&mut Increment, &mut Base, 7), 14); }
EOF
"$heavy" rustc --edition=2024 "$out/oracle.rs" -o "$out/rust-program"
"$heavy" "$out/rust-program"
if "$heavy" "$converter" --manifest "$out/manifest.json" "$out/not-concrete.rs" calculate; then
    echo 'open service API was incorrectly accepted as a concrete program' >&2
    exit 1
fi
test ! -e "$out/not-concrete.rs"
for mutation in duplicate_checked duplicate_typed missing_checked missing_typed wrong_member wrong_slot wrong_id incomplete; do
    case $mutation in
        duplicate_checked) filter='.open_template_proofs[0].expressions |= (. + [first(.[] | select(.callee == "Other.zero"))])' ;;
        duplicate_typed) filter='.expressions |= (. + [first(.[] | select(.callee == "Other.zero" and .phase == "typed"))])' ;;
        missing_checked) filter='.open_template_proofs[0].expressions |= map(select(.callee != "Other.zero"))' ;;
        missing_typed) filter='.expressions |= map(select(.callee != "Other.zero" or .phase != "typed"))' ;;
        wrong_member) filter='(.open_template_proofs[0].expressions[] | select(.callee == "Other.zero")).member = 1' ;;
        wrong_slot) filter='(.open_template_proofs[0].expressions[] | select(.callee == "Other.zero")).slot = 0' ;;
        wrong_id) filter='(.contracts[] | select(.caller == "calculate")).needs[1].hops[0].id_lo = 0' ;;
        incomplete) filter='.open_template_proofs[0].facts_complete = false' ;;
    esac
    jq "$filter" "$out/facts.json" >"$out/$mutation.facts.json"
    manifest "$out/$mutation.facts.json" >"$out/$mutation.manifest.json"
    if "$heavy" "$converter" --audit "$out/$mutation.manifest.json" "$out/$mutation.audit.json" calculate 2>"$out/$mutation.err"; then
        echo "unexpected acceptance: $mutation" >&2
        exit 1
    fi
    case $mutation in
        incomplete) grep -q 'facts identity mismatch' "$out/$mutation.err"; test ! -e "$out/$mutation.audit.json" ;;
        *)
            if [[ $mutation == wrong_id ]]; then
                reason='unsupported or absent exact abstract service contract'
            else
                reason='service operation lacks unique exact contract, call or argument proof'
            fi
            jq -e --arg reason "$reason" '(.abstract_emission_ok|not) and any(.diagnostics[]; .reason==$reason and .start<.end)' "$out/$mutation.audit.json" >/dev/null ;;
    esac
    printf 'refused %s\n' "$mutation"
done
