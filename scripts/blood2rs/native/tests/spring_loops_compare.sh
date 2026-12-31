#!/usr/bin/env bash
# Compare the actual upstream loop functions newly projected by the v2.1 reader,
# and repeat earlier 2050 observations on the single complete non-test output.
set -euo pipefail
if (( $# != 7 )); then
    echo 'usage: spring_loops_compare.sh BLOOD RUSTC WORKSPACE GENERATED_RS PREVIOUS_RUNTIME_RESULT RELEASE_RLIB_ROOT NEW_OUT' >&2; exit 2
fi
blood="$(realpath "$1")";rustc="$(realpath "$2")";workspace="$(realpath "$3")";generated="$(realpath "$4")";prev="$(realpath "$5")";runtime="$(realpath "$6")"
out="$7";mkdir "$out";out="$(realpath "$out")"
mkdir -p "$out/oracle/libs/ui"
for file in motion.blood motion_tokens.blood spring.blood motion_tests.blood spring_tests.blood;do
 cp "$workspace/libs/ui/$file" "$out/oracle/libs/ui/$file"
 cmp "$workspace/libs/ui/$file" "$out/oracle/libs/ui/$file"
 sha256sum "$workspace/libs/ui/$file" >> "$out/source.sha256"
done
mv "$out/oracle/libs/ui/spring_tests.blood" "$out/oracle/libs/ui/spring_probe.blood"
mv "$out/oracle/libs/ui/motion_tests.blood" "$out/oracle/libs/ui/motion_probe.blood"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["libs/ui"] }' >"$out/oracle/workspace.blood"
printf '%s\n' 'Package { name: "ui", version: "0.1.0", entry: "ui.motion.main", caps: [.Stdio] }' >"$out/oracle/libs/ui/package.blood"
cat >> "$out/oracle/libs/ui/spring_probe.blood" <<'BLOOD'

pub fn ref_rune(i: u64) -> ui.motion.Spring { rune_spring(i) }
pub fn ref_token(i: u64) -> ui.motion.Spring { token_spring(i) }
pub fn ref_start(s: ui.motion.Spring,j:u64) -> ui.motion.Segment { start(s,j) }
pub fn ref_pose_hash() -> u64 { pose_hash(1800) }
pub fn ref_tokens_hash() -> u64 { token_curves_hash() }
pub fn ref_worst(s:ui.motion.Spring,x:f32,v:f32) -> f64 { worst_error(s,x,v) }
pub fn ref_after_frames(seg:ui.motion.Segment,t:f32,frames:u64) -> ui.motion.Pose { pose_after_frames(seg,t,frames) }
pub fn ref_tail(seg:ui.motion.Segment,t:f32,ep:f32,ev:f32) -> bool { tail_holds(seg,t,ep,ev) }
BLOOD
cat >> "$out/oracle/libs/ui/motion_probe.blood" <<'BLOOD'

pub fn ref_run(mut m: ui.motion.Value,s:ui.motion.Spring,t:f32) -> u64 { run_for(mut m,s,t) }
BLOOD
cat >> "$out/oracle/libs/ui/spring.blood" <<'BLOOD'

pub fn main() -> u8 {
    provide { std.sys.Host } {
        let ph=ui.spring_tests.ref_pose_hash()
        let th=ui.spring_tests.ref_tokens_hash()
        assert ph == 12_538_169_596_750_660_875
        assert th == 409_264_826_125_514_849
        std.sys.Stdio.write_out("loop-pose-hash $ph\n") ?? return 1u8
        std.sys.Stdio.write_out("loop-token-hash $th\n") ?? return 1u8
        for i: u64 in 0..30 {
            let s=if i<24 {ui.spring_tests.ref_token(i)}else{ui.spring_tests.ref_rune(i-24)}
            std.sys.Stdio.write_out("settling $i ${settling(s,0.001).to_bits()}\n") ?? return 1u8
            for j: u64 in 0..4 {
                let seg=ui.spring_tests.ref_start(s,j)
                let ts=settle_after(seg,0.001)
                let ts2=settle_within(seg,0.005,0.04)
                let holds=ui.spring_tests.ref_tail(seg,ts,0.001_01,0.010_1)
                std.sys.Stdio.write_out("settle $i $j ${ts.to_bits()} ${ts2.to_bits()} $holds\n") ?? return 1u8
            }
            let m=rest(0.0)
            retarget(mut m,100.0)
            let n=ui.motion_tests.ref_run(mut m,s,2.0)
            std.sys.Stdio.write_out("run-for $i $n ${m.x.to_bits()} ${m.v.to_bits()} ${m.to.to_bits()}\n") ?? return 1u8
        }
        for i:u64 in 0..6 {
            let s=ui.spring_tests.ref_rune(i)
            let states:Vec<(f32,f32)>=[(0.0,0.0),(0.0,25.0),(0.7,-8.0)]
            for (x,v) in states {
                let err=ui.spring_tests.ref_worst(s,x,v)
                assert err <= 1.0
                std.sys.Stdio.write_out("worst $i ${err.to_bits()}\n") ?? return 1u8
            }
            let seg=segment(s,0.7,-8.0,1.0)
            for n:u64 in [3u64,15u64,30u64] {
                let p=ui.spring_tests.ref_after_frames(seg,0.24,n)
                std.sys.Stdio.write_out("pose-frames $i $n ${p.x.to_bits()} ${p.v.to_bits()}\n") ?? return 1u8
            }
        }
        0u8
    }
}
BLOOD
python3 - "$workspace" "$out/oracle" <<'PY'
import pathlib,sys
src,dst=map(pathlib.Path,sys.argv[1:])
for a,b in [('spring.blood','spring.blood'),('spring_tests.blood','spring_probe.blood'),('motion_tests.blood','motion_probe.blood')]:
 assert (dst/'libs/ui'/b).read_bytes().startswith((src/'libs/ui'/a).read_bytes())
PY
export BLOOD_JOBS=1
(cd "$out/oracle"; "$blood" --db "$out/blood-db" build --offline --dev ui.motion.main -o "$out/oracle-blood") >"$out/blood-build.log" 2>&1
"$out/oracle-blood" >"$out/loop-blood.stdout"
cat "$prev/runtime-compare/blood.stdout" "$out/loop-blood.stdout" >"$out/blood.stdout"
python3 - "$generated" "$prev" "$out/probe.rs" <<'PY'
import pathlib,sys
gen,prev,out=map(pathlib.Path,sys.argv[1:])
old=(prev/'converted.rs').read_bytes();probe=(prev/'runtime-compare/probe.rs').read_bytes()
assert probe.startswith(old)
suffix=probe[len(old):]
assert suffix.count(b'fn main()')==1
out.write_bytes(gen.read_bytes()+suffix.replace(b'fn main()',b'fn runtime_reference()'))
PY
cat >> "$out/probe.rs" <<'RS'
fn main() {
    runtime_reference();
    let ph=pose_hash(1800);
    let th=token_curves_hash();
    assert_eq!(ph,12_538_169_596_750_660_875);
    assert_eq!(th,409_264_826_125_514_849);
    println!("loop-pose-hash {ph}");
    println!("loop-token-hash {th}");
    for i in 0..30 {
        let s=if i<24 {token_spring(i)}else{rune_spring(i-24)};
        println!("settling {i} {}",settling(s,0.001).to_bits());
        for j in 0..4 {
            let seg=start(s,j);
            let ts=settle_after(seg,0.001);
            let ts2=settle_within(seg,0.005,0.04);
            let holds=tail_holds(seg,ts,0.001_01,0.010_1);
            println!("settle {i} {j} {} {} {holds}",ts.to_bits(),ts2.to_bits());
        }
        let mut m=rest(0.0);
        retarget(&mut m,100.0);
        let n=run_for(&mut m,s,2.0);
        println!("run-for {i} {n} {} {} {}",m.x.to_bits(),m.v.to_bits(),m.to.to_bits());
    }
    for i in 0..6 {
        let s=rune_spring(i);
        for (x,v) in [(0.0,0.0),(0.0,25.0),(0.7,-8.0)] {
            let err=worst_error(s,x,v);
            assert!(err<=1.0);
            println!("worst {i} {}",err.to_bits());
        }
        let seg=segment(s,0.7,-8.0,1.0);
        for n in [3,15,30] {
            let p=pose_after_frames(seg,0.24,n);
            println!("pose-frames {i} {n} {} {}",p.x.to_bits(),p.v.to_bits());
        }
    }
}
RS
python3 - "$generated" "$out/probe.rs" <<'PY'
import pathlib,sys
a,b=map(pathlib.Path,sys.argv[1:]);assert b.read_bytes().startswith(a.read_bytes())
PY
mapfile -t math < <(find "$runtime" -name 'libheme_math-*.rlib' -print | sort)
mapfile -t rt < <(find "$runtime" -name 'libheme_rt-*.rlib' -print | sort)
(( ${#math[@]}==1 && ${#rt[@]}==1 ))
mapfile -t depdirs < <(find "$runtime" -name '*.rlib' -printf '%h\n'|sort -u)
args=();for d in "${depdirs[@]}";do args+=(-L "dependency=$d");done
sha256sum "${math[0]}" "${rt[0]}" >"$out/runtime.sha256"
"$rustc" --edition=2024 -O -C panic=abort --extern "heme_math=${math[0]}" --extern "heme_rt=${rt[0]}" "${args[@]}" "$out/probe.rs" -o "$out/rust-oracle" >"$out/rust-build.log" 2>&1
"$out/rust-oracle" >"$out/rust.stdout"
grep -Fx 'loop-pose-hash 12538169596750660875' "$out/blood.stdout"
grep -Fx 'loop-token-hash 409264826125514849' "$out/blood.stdout"
diff -u "$out/blood.stdout" "$out/rust.stdout"
printf '%s\n' "$(wc -l < "$out/blood.stdout") exact original Blood / Rust rows; actual emitted loop-pose and loop-token hashes both match upstream pins."
sha256sum "$generated" "$out/blood.stdout" "$out/rust.stdout"
