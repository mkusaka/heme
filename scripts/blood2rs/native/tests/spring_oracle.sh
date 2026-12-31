#!/usr/bin/env bash
# Native reference vectors from the actual unchanged staged Switchblade declarations.
# The wrapper and probes live in a separate fresh oracle directory.
set -euo pipefail
if (( $# != 3 )); then
  echo 'usage: spring_oracle.sh OFFICIAL_BLOOD STAGED_SWITCHBLADE_ROOT NEW_OUT' >&2
  exit 2
fi
blood="$(realpath "$1")"; stage="$(realpath "$2")"; out="$3"
mkdir "$out"; out="$(realpath "$out")"
mkdir -p "$out/oracle/libs/ui"
file=libs/ui/spring.blood
cp "$stage/$file" "$out/oracle/$file"
cmp "$stage/$file" "$out/oracle/$file"
sha256sum "$stage/$file" > "$out/source.sha256"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["libs/ui"] }' > "$out/oracle/workspace.blood"
printf '%s\n' 'Package { name: "ui", version: "0.1.0", entry: "ui.motion.main", caps: [.Stdio] }' > "$out/oracle/libs/ui/package.blood"
# Add only a probe entrypoint to the copied file. The original declaration bytes
# are preserved as its prefix, and never adjusted to make generated Rust pass.
cat >> "$out/oracle/$file" <<'BLOOD'

pub fn main() -> u8 {
    provide { std.sys.Host } {
        let poses: Vec<(f32,f32,f32)>=[
            (1.5,-2.0,11.25),(0.0,-0.0,-5.5),(std.f32.MAX,std.f32.MIN,2.5),
            (std.f32.NAN,1.0,-5.5),(1.0,std.f32.INFINITY,-5.5),(std.f32.NEG_INFINITY,0.0,0.0)]
        for (x,v,f) in poses {
            let p=finite_pose(x,v,f)
            std.sys.Stdio.write_out("pose ${p.x.to_bits()} ${p.v.to_bits()}\n") ?? return 1u8
        }
        let rest:Vec<f32>=[0.0,-0.0,4.25,std.f32.MAX,std.f32.NAN,std.f32.INFINITY]
        for x in rest {
            let s=rest_segment(x)
            let is_rest=s.form is Form.Rest
            std.sys.Stdio.write_out("rest ${s.target.to_bits()} ${s.x0.to_bits()} ${s.v0.to_bits()} $is_rest\n") ?? return 1u8
        }
        let hypots:Vec<(f32,f32)>=[(3.0,4.0),(0.0,-0.0),(-3.0,4.0),(1e30,1e30),
            (std.f32.MAX,1.0),(std.f32.INFINITY,1.0),(1e-30,1e-30)]
        for (a,b) in hypots {
            let r=hypot_f32(a,b)
            std.sys.Stdio.write_out("hypot ${r.to_bits()}\n") ?? return 1u8
        }
        let tapers:Vec<(f32,f32,f32,f32)>=[(2.5,-1.5,10.0,2.0),(2.5,-1.5,10.0,3.0),
            (2.5,-1.5,10.0,3.25),(2.5,-1.5,10.0,3.5),(2.5,-1.5,10.0,3.75),
            (2.5,-1.5,10.0,4.0),(2.5,-1.5,10.0,std.f32.INFINITY),(std.f32.NAN,1.0,10.0,3.5)]
        for (dx,v,target,t) in tapers {
            let p=taper_pose(dx,v,target,t)
            std.sys.Stdio.write_out("taper ${p.x.to_bits()} ${p.v.to_bits()}\n") ?? return 1u8
        }
        0u8
    }
}
BLOOD
# Verify the original stage is still an exact prefix of the oracle copy.
python3 - "$stage/$file" "$out/oracle/$file" <<'PY'
import pathlib,sys
a,b=[pathlib.Path(x).read_bytes() for x in sys.argv[1:]]
assert b.startswith(a)
PY
export BLOOD_JOBS=1
(cd "$out/oracle"; "$blood" --db "$out/blood-db" build --offline --dev ui.motion.main -o "$out/oracle-blood") > "$out/blood-build.log" 2>&1
"$out/oracle-blood" > "$out/blood.stdout"
test "$(wc -l < "$out/blood.stdout")" -eq 27
cat "$out/blood.stdout"
