#!/usr/bin/env bash
# Compare a compiler-generated Rust translation against the real pinned Blood oracle.
set -euo pipefail
if (( $# != 4 )); then
  echo 'usage: spring_compare.sh RUSTC GENERATED_RS BLOOD_ORACLE_OUT NEW_OUT' >&2
  exit 2
fi
rustc="$(realpath "$1")"; generated="$(realpath "$2")"; oracle="$(realpath "$3")"; out="$4"
mkdir "$out"; out="$(realpath "$out")"
cp "$generated" "$out/probe.rs"
cat >> "$out/probe.rs" <<'RS'
fn main() {
    for (x,v,f) in [(1.5,-2.0,11.25),(0.0,-0.0,-5.5),(f32::MAX,f32::MIN,2.5),
        (f32::NAN,1.0,-5.5),(1.0,f32::INFINITY,-5.5),(f32::NEG_INFINITY,0.0,0.0)] {
        let p=finite_pose(x,v,f); println!("pose {} {}",p.x.to_bits(),p.v.to_bits());
    }
    for x in [0.0,-0.0,4.25,f32::MAX,f32::NAN,f32::INFINITY] {
        let s=rest_segment(x); println!("rest {} {} {} {}",s.target.to_bits(),s.x0.to_bits(),s.v0.to_bits(),matches!(s.form,Form::Rest));
    }
    for (a,b) in [(3.0,4.0),(0.0,-0.0),(-3.0,4.0),(1e30,1e30),
        (f32::MAX,1.0),(f32::INFINITY,1.0),(1e-30,1e-30)] {
        println!("hypot {}",hypot_f32(a,b).to_bits());
    }
    for (dx,v,target,t) in [(2.5,-1.5,10.0,2.0),(2.5,-1.5,10.0,3.0),
        (2.5,-1.5,10.0,3.25),(2.5,-1.5,10.0,3.5),(2.5,-1.5,10.0,3.75),
        (2.5,-1.5,10.0,4.0),(2.5,-1.5,10.0,f32::INFINITY),(f32::NAN,1.0,10.0,3.5)] {
        let p=taper_pose(dx,v,target,t); println!("taper {} {}",p.x.to_bits(),p.v.to_bits());
    }
}
RS
python3 - "$generated" "$out/probe.rs" <<'PY'
import pathlib,sys
a,b=[pathlib.Path(x).read_bytes() for x in sys.argv[1:]]
assert b.startswith(a)
PY
"$rustc" --edition=2024 -O "$out/probe.rs" -o "$out/rust-oracle"
"$out/rust-oracle" > "$out/rust.stdout"
diff -u "$oracle/blood.stdout" "$out/rust.stdout"
printf '%s\n' '27/27 exact bitwise/reference output rows matched (all generated Rust unchanged)'
sha256sum "$generated" "$oracle/blood.stdout" "$out/rust.stdout"
