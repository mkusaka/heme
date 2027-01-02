#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: order_derive.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 scratch=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
mkdir "$scratch"
scratch=$(cd "$scratch" && pwd)
ws=$scratch/workspace
mkdir -p "$ws/app" "$scratch/src"
cp -R "$pinned/std" "$ws/std"
git -C "$ws" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
rel=app/order_derive_probe.blood
cp "$here/order_derive_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$scratch/test-db" app)
"$heavy" "$facts" "$ws" "$scratch/db" --batch "$rel" > "$scratch/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$scratch/raw.jsonl" > "$scratch/facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$scratch/syntax.json"
root=order_probe.Response
"$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/facts.json" "$scratch/src/lib.rs" "$root"
cat > "$scratch/Cargo.toml" <<EOF
[package]
name = "order-derive-probe"
version = "0.1.0"
edition = "2024"
[dependencies]
heme-rt = { path = "$repo/crates/heme-rt" }
EOF
mkdir "$scratch/tests"
cat > "$scratch/tests/behavior.rs" <<'EOF'
use core::cmp::Ordering;
use heme_rt::BloodOrd;
use order_derive_probe::{Measurement, Response};

#[test]
fn blood_comparison_and_unorderedness() {
    let a = Measurement { rank: 0, samples: [f64::NAN, 1.0] };
    let b = Measurement { rank: 0, samples: [f64::NAN, 2.0] };
    assert_eq!(a.blood_cmp(&b), Ordering::Less);
    assert!(a.blood_unordered());
    let c = Measurement { rank: 1, samples: [-0.0, 1.0] };
    let d = Measurement { rank: 1, samples: [0.0, 1.0] };
    assert_eq!(c.blood_cmp(&d), Ordering::Equal);
    assert!(!c.blood_unordered());
    let s = Response::Sample(a);
    assert_eq!(s.blood_cmp(&Response::Other { flag: false }), Ordering::Less);
    assert!(s.blood_unordered());
    assert_eq!(f64::NAN.blood_cmp(&f64::INFINITY), Ordering::Greater);
}
EOF
"$heavy" cargo test --offline --manifest-path "$scratch/Cargo.toml"
jq -c '(.contracts[] | select(.caller=="order_probe.Response") | .variants) |= reverse' "$scratch/facts.json" > "$scratch/reordered.json"
if "$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/reordered.json" "$scratch/refused.rs" "$root" 2> "$scratch/refused.stderr"; then
    echo 'accepted contradictory variant order' >&2; exit 1
fi
grep 'Ord derive needs exact checked field and variant order' "$scratch/refused.stderr"
test ! -e "$scratch/refused.rs"
