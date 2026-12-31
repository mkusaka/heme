#!/usr/bin/env bash
# Real compiler-derived evidence, no fabricated facts. The stage contains the
# pinned Switchblade finite_pose+Pose dependency closure and remains read-only.
set -euo pipefail
if (( $# != 5 )); then
  echo 'usage: smoke_real.sh BLOOD_FACTS NATIVE RUSTC STAGED_SWITCHBLADE_ROOT NEW_OUT' >&2
  exit 2
fi
facts="$(realpath "$1")"; native="$(realpath "$2")"; rustc="$(realpath "$3")"
stage="$(realpath "$4")"; out="$5"
mkdir "$out"
out="$(realpath "$out")"
file=libs/ui/spring.blood
"$facts" "$stage" "$out/db" "$file" --syntax > "$out/syntax.json"
"$facts" "$stage" "$out/db" "$file" > "$out/facts.json"
"$native" "$stage/$file" "$out/syntax.json" "$out/facts.json" "$out/converted.rs" ui.motion.finite_pose
# Include verbatim generated declarations at crate root, then add a test harness.
# No edit or patch of the emitted Rust's functions.
cat "$out/converted.rs" > "$out/probe.rs"
cat >> "$out/probe.rs" <<'RS'
#[test]
fn finite() {
    let pairs = [(1.5, -2.0), (0.0, -0.0), (f32::MAX, f32::MIN)];
    for (x,v) in pairs {
        let p=finite_pose(x,v,11.25);
        assert_eq!(p.x.to_bits(),x.to_bits());
        assert_eq!(p.v.to_bits(),v.to_bits());
    }
}
#[test]
fn fallback() {
    for (x,v) in [(f32::NAN,1.0),(1.0,f32::INFINITY),(f32::NEG_INFINITY,0.0)] {
        let p=finite_pose(x,v,-5.5);
        assert_eq!(p.x.to_bits(),(-5.5_f32).to_bits());
        assert_eq!(p.v.to_bits(),0.0_f32.to_bits());
    }
}
RS
"$rustc" --edition 2024 --test -O "$out/probe.rs" -o "$out/probe"
"$out/probe"
sha256sum "$stage/$file" "$out/syntax.json" "$out/facts.json" "$out/converted.rs"
