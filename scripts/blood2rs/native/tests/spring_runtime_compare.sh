#!/usr/bin/env bash
# Actual closed-form Spring, derive traits, token dispatch; generated Rust unchanged.
set -euo pipefail
if (( $# != 6 )); then
    echo 'usage: spring_runtime_compare.sh BLOOD RUSTC CHECKED_WORKSPACE GENERATED_RS PINNED_RUNTIME_RLIB_ROOT NEW_OUT' >&2
    exit 2
fi
blood="$(realpath "$1")"; rustc="$(realpath "$2")"; workspace="$(realpath "$3")"; generated="$(realpath "$4")"; runtime="$(realpath "$5")"
out="$6"; mkdir "$out"; out="$(realpath "$out")"
mkdir -p "$out/oracle/libs/ui"
for file in motion.blood motion_tokens.blood spring.blood motion_tests.blood spring_tests.blood; do
    cp "$workspace/libs/ui/$file" "$out/oracle/libs/ui/$file"
    cmp "$workspace/libs/ui/$file" "$out/oracle/libs/ui/$file"
    sha256sum "$workspace/libs/ui/$file" >> "$out/source.sha256"
done
mv "$out/oracle/libs/ui/spring_tests.blood" "$out/oracle/libs/ui/spring_probe.blood"
mv "$out/oracle/libs/ui/motion_tests.blood" "$out/oracle/libs/ui/motion_probe.blood"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["libs/ui"] }' > "$out/oracle/workspace.blood"
printf '%s\n' 'Package { name: "ui", version: "0.1.0", entry: "ui.motion.main", caps: [.Stdio] }' > "$out/oracle/libs/ui/package.blood"
cat >> "$out/oracle/libs/ui/spring_probe.blood" <<'BLOOD'

pub fn reference_rune(i: u64) -> ui.motion.Spring { rune_spring(i) }
pub fn reference_token(i: u64) -> ui.motion.Spring { token_spring(i) }
pub fn reference_start(s: ui.motion.Spring,j: u64) -> ui.motion.Segment { start(s,j) }
pub fn reference_pose_hash(n: u64) -> u64 { pose_hash(n) }
BLOOD
cat >> "$out/oracle/libs/ui/motion_probe.blood" <<'BLOOD'

pub fn reference_after(s: ui.motion.Spring, fps: u64, seconds: f32) -> ui.motion.Value { after_at(s,fps,seconds) }
BLOOD
cat >> "$out/oracle/libs/ui/spring.blood" <<'BLOOD'

pub fn main() -> u8 {
    provide { std.sys.Host } {
        // Reuse the upstream source's exact Rune input schedule for each row.
        for i: u64 in 0..1800 {
            let s=ui.spring_tests.reference_rune(i % 6)
            let t: f32 = (i / 6).to_f32() * 0.004
            let p=sample(s,0.7,-8.0,1.0,t)
            std.sys.Stdio.write_out("curve $i ${p.x.to_bits()} ${p.v.to_bits()}\n") ?? return 1u8
        }
        let pinned=ui.spring_tests.reference_pose_hash(1800)
        assert pinned == 12_538_169_596_750_660_875
        std.sys.Stdio.write_out("pinned $pinned\n") ?? return 1u8
        let configs: Vec<Spring> = [
            Spring{duration:0.5,bounce:0.15},Spring{duration:40.25,bounce:-40.25},
            Spring{duration:0.0,bounce:-0.0},Spring{duration:-0.0,bounce:0.0},
            Spring{duration:std.f32.from_bits(0x7fc0_0001u32),bounce:0.0},
            Spring{duration:std.f32.from_bits(0xffc0_1234u32),bounce:0.0},
            Spring{duration:std.f32.INFINITY,bounce:std.f32.NAN},
            Spring{duration:-1.0,bounce:-0.999}]
        for s in configs {
            let eq=s == s
            let h=std.Hash.hash(s)
            let f=flat(s)
            std.sys.Stdio.write_out("derive $s $eq $h ${omega(s).to_bits()} ${zeta(s).to_bits()} ${f.bounce.to_bits()}\n") ?? return 1u8
        }
        let signed_a=Spring{duration:0.0,bounce:-0.0}
        let signed_b=Spring{duration:-0.0,bounce:0.0}
        std.sys.Stdio.write_out("zero ${signed_a == signed_b} ${std.Hash.hash(signed_a)==std.Hash.hash(signed_b)}\n") ?? return 1u8
        let tokens=[INSTANT,SNAP,SETTLE,REFLOW,GLIDE,MORPH,POP,DRIFT,SWIFT,LEAD,TRAIL,CAMERA]
        for t in tokens {std.sys.Stdio.write_out("token $t ${t==t}\n") ?? return 1u8}
        for i: u64 in 0..24 {
            let s=ui.spring_tests.reference_token(i)
            std.sys.Stdio.write_out("preset $i ${s.duration.to_bits()} ${s.bounce.to_bits()}\n") ?? return 1u8
        }
        for i: u64 in 0..6 {
            let s=ui.spring_tests.reference_rune(i)
            for j: u64 in 0..4 {
                let seg=ui.spring_tests.reference_start(s,j)
                for t: f32 in [0.0f32,0.05f32,0.71f32,3.25f32,4.0f32] {
                    let p=pose(seg,t)
                    let (ex,ev)=raw_envelopes(seg,t)
                    let ok=settled_from(seg,t,0.1,2.0)
                    let rt=retarget_at(s,seg,t,-1.5)
                    let p2=pose(rt,0.0)
                    std.sys.Stdio.write_out("segment $i $j ${p.x.to_bits()} ${p.v.to_bits()} ${ex.to_bits()} ${ev.to_bits()} $ok ${p2.x.to_bits()} ${p2.v.to_bits()}\n") ?? return 1u8
                }
            }
            let m=rest(0.0)
            retarget(mut m,1.0)
            for j: u64 in 0..10 {
                let active=advance(mut m,s,1.0/60.0,0.001)
                std.sys.Stdio.write_out("advance $i $j ${m.x.to_bits()} ${m.v.to_bits()} ${m.to.to_bits()} $active ${moving(m)}\n") ?? return 1u8
            }
            std.sys.Stdio.write_out("value $m ${m==m}\n") ?? return 1u8
            for fps: u64 in [30u64,60u64,120u64] {
                let a=ui.motion_tests.reference_after(s,fps,0.2)
                std.sys.Stdio.write_out("after $i $fps ${a.x.to_bits()} ${a.v.to_bits()} ${a.to.to_bits()}\n") ?? return 1u8
            }
        }
        0u8
    }
}
BLOOD
python3 - "$workspace" "$out/oracle" <<'PY'
import pathlib,sys
src,dst=map(pathlib.Path,sys.argv[1:])
for original,copy in [('spring.blood','spring.blood'),('spring_tests.blood','spring_probe.blood'),('motion_tests.blood','motion_probe.blood')]:
 assert (dst/'libs/ui'/copy).read_bytes().startswith((src/'libs/ui'/original).read_bytes())
PY
export BLOOD_JOBS=1
(cd "$out/oracle"; "$blood" --db "$out/blood-db" build --offline --dev ui.motion.main -o "$out/oracle-blood") >"$out/blood-build.log" 2>&1
"$out/oracle-blood" > "$out/blood.stdout"
cp "$generated" "$out/probe.rs"
cat >> "$out/probe.rs" <<'RS'
fn main() {
    let mut h=14695981039346656037u64;
    for i in 0..1800 {
        let s=rune_spring(i%6);
        let t=(i/6) as f32*0.004f32;
        let p=sample(s,0.7,-8.0,1.0,t);
        println!("curve {i} {} {}",p.x.to_bits(),p.v.to_bits());
        h=fnv(fnv(h,p.x.to_bits()),p.v.to_bits());
    }
    assert_eq!(h,12_538_169_596_750_660_875);
    println!("pinned {h}");
    let configs=[
        Spring{duration:0.5,bounce:0.15},Spring{duration:40.25,bounce:-40.25},
        Spring{duration:0.0,bounce:-0.0},Spring{duration:-0.0,bounce:0.0},
        Spring{duration:f32::from_bits(0x7fc00001),bounce:0.0},
        Spring{duration:f32::from_bits(0xffc01234),bounce:0.0},
        Spring{duration:f32::INFINITY,bounce:f32::NAN},
        Spring{duration:-1.0,bounce:-0.999}];
    for s in configs {
        let eq=s==s;let h=::heme_rt::Hash::hash(&s);let f=flat(s);
        println!("derive {s} {eq} {h} {} {} {}",omega(s).to_bits(),zeta(s).to_bits(),f.bounce.to_bits());
    }
    let a=Spring{duration:0.0,bounce:-0.0};
    let b=Spring{duration:-0.0,bounce:0.0};
    println!("zero {} {}",a==b,::heme_rt::Hash::hash(&a)==::heme_rt::Hash::hash(&b));
    for t in [INSTANT,SNAP,SETTLE,REFLOW,GLIDE,MORPH,POP,DRIFT,SWIFT,LEAD,TRAIL,CAMERA] {
        println!("token {t} {}",t==t);
    }
    for i in 0..24 {
        let s=token_spring(i);
        println!("preset {i} {} {}",s.duration.to_bits(),s.bounce.to_bits());
    }
    for i in 0..6 {
        let s=rune_spring(i);
        for j in 0..4 {
            let seg=start(s,j);
            for t in [0.0,0.05,0.71,3.25,4.0] {
                let p=pose(seg,t);
                let (ex,ev)=raw_envelopes(seg,t);
                let ok=settled_from(seg,t,0.1,2.0);
                let rt=retarget_at(s,seg,t,-1.5);
                let p2=pose(rt,0.0);
                println!("segment {i} {j} {} {} {} {} {ok} {} {}",p.x.to_bits(),p.v.to_bits(),ex.to_bits(),ev.to_bits(),p2.x.to_bits(),p2.v.to_bits());
            }
        }
        let mut m=rest(0.0);
        retarget(&mut m,1.0);
        for j in 0..10 {
            let active=advance(&mut m,s,1.0/60.0,0.001);
            println!("advance {i} {j} {} {} {} {active} {}",m.x.to_bits(),m.v.to_bits(),m.to.to_bits(),moving(m));
        }
        println!("value {m} {}",m==m);
        for fps in [30,60,120] {
            let a=after_at(s,fps,0.2);
            println!("after {i} {fps} {} {} {}",a.x.to_bits(),a.v.to_bits(),a.to.to_bits());
        }
    }
}
RS
python3 - "$generated" "$out/probe.rs" <<'PY'
import pathlib,sys
a,b=[pathlib.Path(x).read_bytes() for x in sys.argv[1:]]
assert b.startswith(a)
PY
mapfile -t math < <(find "$runtime" -name 'libheme_math-*.rlib' -print | sort)
mapfile -t rt < <(find "$runtime" -name 'libheme_rt-*.rlib' -print | sort)
if (( ${#math[@]} != 1 || ${#rt[@]} != 1 )); then echo 'expected unique pinned runtime math/rt rlibs' >&2;exit 2;fi
mapfile -t depdirs < <(find "$runtime" -name '*.rlib' -printf '%h\n' | sort -u)
args=();for d in "${depdirs[@]}"; do args+=(-L "dependency=$d");done
sha256sum "${math[0]}" "${rt[0]}" >"$out/runtime.sha256"
"$rustc" --edition=2024 -O -C panic=abort --extern "heme_math=${math[0]}" --extern "heme_rt=${rt[0]}" "${args[@]}" "$out/probe.rs" -o "$out/rust-oracle" >"$out/rust-build.log" 2>&1
"$out/rust-oracle" > "$out/rust.stdout"
test "$(grep -c '^curve ' "$out/blood.stdout")" -eq 1800
grep -Fx 'pinned 12538169596750660875' "$out/blood.stdout"
diff -u "$out/blood.stdout" "$out/rust.stdout"
printf '%s\n' "$(wc -l < "$out/blood.stdout") exact original Blood / generated Rust rows (includes all 1800 upstream pinned-pose vectors)"
sha256sum "$generated" "$out/blood.stdout" "$out/rust.stdout"
