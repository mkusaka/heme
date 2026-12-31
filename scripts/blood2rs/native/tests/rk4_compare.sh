#!/usr/bin/env bash
# Compare real compiler-generated Spring test helpers to the official pinned Blood source.
set -euo pipefail
if (( $# != 5 )); then
    echo 'usage: rk4_compare.sh BLOOD RUSTC CHECKED_SOURCE_WORKSPACE GENERATED_RS NEW_OUT' >&2
    exit 2
fi
blood="$(realpath "$1")"; rustc="$(realpath "$2")"; stage="$(realpath "$3")"; generated="$(realpath "$4")"
out="$5"; mkdir "$out"; out="$(realpath "$out")"
mkdir -p "$out/oracle/libs/ui"
for file in motion.blood motion_tokens.blood spring.blood motion_tests.blood spring_tests.blood; do
    cp "$stage/libs/ui/$file" "$out/oracle/libs/ui/$file"
    cmp "$stage/libs/ui/$file" "$out/oracle/libs/ui/$file"
    sha256sum "$stage/libs/ui/$file" >> "$out/source.sha256"
done
# The official build excludes *_tests.blood from executable entry discovery;
# rename just the oracle copy while keeping every original source byte.
mv "$out/oracle/libs/ui/spring_tests.blood" "$out/oracle/libs/ui/spring_probe.blood"
cat > "$out/oracle/workspace.blood" <<'BLOOD'
Workspace { toolchain: "0.0.28", members: ["libs/ui"] }
BLOOD
cat > "$out/oracle/libs/ui/package.blood" <<'BLOOD'
Package { name: "ui", version: "0.1.0", entry: "ui.spring_tests.main", caps: [.Stdio] }
BLOOD
cat >> "$out/oracle/libs/ui/spring_probe.blood" <<'BLOOD'

pub fn main() -> u8 {
    provide { std.sys.Host } {
        let near_values: Vec<(f32,f32,f32)> = [(0.0,-0.0,0.0),(1.0,1.0,0.01),(0.5,0.51,0.02),
            (0.5,0.6,0.01),(std.f32.NAN,0.0,1.0),(std.f32.INFINITY,std.f32.INFINITY,1.0)]
        for (got,want,tol) in near_values {
            std.sys.Stdio.write_out("near ${near(got,want,tol)}\n") ?? return 1u8
        }
        for i: u64 in 0..6 { std.sys.Stdio.write_out("checkpoint ${checkpoint(i)}\n") ?? return 1u8 }
        let inputs: Vec<(f64,f64,f64,f64,f64)> = [(100.0,10.0,0.0,0.0,DT),(120.0,14.0,0.7,-8.0,0.001),
            (0.0,0.0,1.0,2.0,0.2),(1.0,0.5,2.5,3.25,0.01),(15.0,22.0,1.0,0.0,DT)]
        for (k,c,x,v,dt) in inputs {
            let a=accel(k,c,x,v)
            let p=rk4(k,c,Rk{x,v},dt)
            std.sys.Stdio.write_out("rk4 ${a.to_bits()} ${p.x.to_bits()} ${p.v.to_bits()}\n") ?? return 1u8
            let repeated=loop (i: u64 = 0, q: Rk = Rk{x,v}) {
                if i == 75 { break q }
                else { continue(i + 1, rk4(k,c,q,dt)) }
            }
            std.sys.Stdio.write_out("repeat ${repeated.x.to_bits()} ${repeated.v.to_bits()}\n") ?? return 1u8
        }
        std.sys.Stdio.write_out("dt ${DT.to_bits()}\n") ?? return 1u8
        0u8
    }
}
BLOOD
python3 - "$stage/libs/ui/spring_tests.blood" "$out/oracle/libs/ui/spring_probe.blood" <<'PY'
import pathlib,sys
a,b=[pathlib.Path(x).read_bytes() for x in sys.argv[1:]]
assert b.startswith(a)
PY
export BLOOD_JOBS=1
(cd "$out/oracle"; "$blood" --db "$out/blood-db" build --offline --dev ui.spring_tests.main -o "$out/oracle-blood") > "$out/blood-build.log" 2>&1
"$out/oracle-blood" > "$out/blood.stdout"
cp "$generated" "$out/probe.rs"
cat >> "$out/probe.rs" <<'RS'
fn main() {
    for (g,w,t) in [(0.0,-0.0,0.0),(1.0,1.0,0.01),(0.5,0.51,0.02),
        (0.5,0.6,0.01),(f32::NAN,0.0,1.0),(f32::INFINITY,f32::INFINITY,1.0)] {
        println!("near {}",near(g,w,t));
    }
    for i in 0..6 { println!("checkpoint {}",checkpoint(i)); }
    for (k,c,x,v,dt) in [(100.0,10.0,0.0,0.0,DT),(120.0,14.0,0.7,-8.0,0.001),
        (0.0,0.0,1.0,2.0,0.2),(1.0,0.5,2.5,3.25,0.01),(15.0,22.0,1.0,0.0,DT)] {
        let a=accel(k,c,x,v);
        let p=rk4(k,c,Rk{x,v},dt);
        println!("rk4 {} {} {}",a.to_bits(),p.x.to_bits(),p.v.to_bits());
        let mut q=Rk{x,v};
        for _ in 0..75 {q=rk4(k,c,q,dt);}
        println!("repeat {} {}",q.x.to_bits(),q.v.to_bits());
    }
    println!("dt {}",DT.to_bits());
}
RS
python3 - "$generated" "$out/probe.rs" <<'PY'
import pathlib,sys
a,b=[pathlib.Path(x).read_bytes() for x in sys.argv[1:]]
assert b.startswith(a)
PY
"$rustc" --edition=2024 -O "$out/probe.rs" -o "$out/rust-oracle" > "$out/rust-build.log" 2>&1
"$out/rust-oracle" > "$out/rust.stdout"
test "$(wc -l < "$out/blood.stdout")" -eq 23
diff -u "$out/blood.stdout" "$out/rust.stdout"
printf '%s\n' '23/23 exact official Blood/Rust observations (includes 5×75 repeated RK4 steps)'
sha256sum "$generated" "$out/blood.stdout" "$out/rust.stdout"
