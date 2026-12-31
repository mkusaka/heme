#!/usr/bin/env bash
# Verify the 19-declaration closed subset produced from the actual full Spring source manifest.
set -euo pipefail
if (( $# != 7 )); then
    echo 'usage: spring_full_compare.sh BLOOD RUSTC CHECKED_WORKSPACE GENERATED_RS SEGMENT_RESULT RK4_RESULT NEW_OUT' >&2
    exit 2
fi
blood="$(realpath "$1")"; rustc="$(realpath "$2")"; workspace="$(realpath "$3")"
generated="$(realpath "$4")"; segment="$(realpath "$5")"; rk4="$(realpath "$6")"
out="$7"; mkdir "$out"; out="$(realpath "$out")"
mkdir -p "$out/oracle/libs/ui"
for file in motion.blood motion_tokens.blood spring.blood motion_tests.blood spring_tests.blood; do
    cp "$workspace/libs/ui/$file" "$out/oracle/libs/ui/$file"
    cmp "$workspace/libs/ui/$file" "$out/oracle/libs/ui/$file"
    sha256sum "$workspace/libs/ui/$file" >> "$out/source.sha256"
done
mv "$out/oracle/libs/ui/spring_tests.blood" "$out/oracle/libs/ui/spring_probe.blood"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["libs/ui"] }' > "$out/oracle/workspace.blood"
printf '%s\n' 'Package { name: "ui", version: "0.1.0", entry: "ui.motion.main", caps: [.Stdio] }' > "$out/oracle/libs/ui/package.blood"
cat >> "$out/oracle/libs/ui/spring_probe.blood" <<'BLOOD'

pub fn extra_hashes() -> Vec<u64> {
    [fnv(0,0), fnv(0xffffffffffffffffu64,0xffffffffu32),
     fnv(14695981039346656037u64,42),fnv(1,0x80000000u32)]
}
BLOOD
cat >> "$out/oracle/libs/ui/spring.blood" <<'BLOOD'

pub fn main() -> u8 {
    provide { std.sys.Host } {
        std.sys.Stdio.write_out("tau ${TAU.to_bits()}\n") ?? return 1u8
        std.sys.Stdio.write_out("maxdur ${MAX_DURATION.to_bits()}\n") ?? return 1u8
        let forms: Vec<Form> = [
            Form.Rest, Form.Under{decay:2.5,omega:3.0,x_cos:1.0,x_sin:2.0,v_cos:3.0,v_sin:4.0},
            Form.Critical{decay:0.125,x_const:1.0,x_lin:2.0,v_const:3.0,v_lin:4.0},
            Form.Over{slow:-0.5,fast:-2.0,x_slow:1.0,x_fast:2.0},
            Form.Under{decay:0.0,omega:3.0,x_cos:0.0,x_sin:0.0,v_cos:0.0,v_sin:0.0},
            Form.Over{slow:-0.0,fast:-2.0,x_slow:0.0,x_fast:0.0}]
        for f in forms { std.sys.Stdio.write_out("scale ${time_scale(f).to_bits()}\n") ?? return 1u8 }
        for h in ui.spring_tests.extra_hashes() { std.sys.Stdio.write_out("fnv $h\n") ?? return 1u8 }
        0u8
    }
}
BLOOD
python3 - "$workspace/libs/ui/spring.blood" "$out/oracle/libs/ui/spring.blood" "$workspace/libs/ui/spring_tests.blood" "$out/oracle/libs/ui/spring_probe.blood" <<'PY'
import pathlib,sys
a,b,c,d=[pathlib.Path(x).read_bytes() for x in sys.argv[1:]]
assert b.startswith(a) and d.startswith(c)
PY
export BLOOD_JOBS=1
(cd "$out/oracle"; "$blood" --db "$out/blood-db" build --offline --dev ui.motion.main -o "$out/oracle-blood") >"$out/blood-build.log" 2>&1
"$out/oracle-blood" > "$out/extra-blood.stdout"
test "$(wc -l < "$out/extra-blood.stdout")" -eq 12
# Existing original Blood results and existing unchanged Rust probe suffixes.
cat "$segment/../spring-oracle-3/blood.stdout" "$rk4/compare-2/blood.stdout" "$out/extra-blood.stdout" > "$out/blood.stdout"
python3 - "$generated" "$segment" "$rk4" "$out/probe.rs" <<'PY'
import pathlib,sys
gen,seg,rk,out=map(pathlib.Path,sys.argv[1:])
source=gen.read_bytes()
for d,sub,name in [(seg,'compare','segment_reference'),(rk,'compare-2','rk4_reference')]:
    old=(d/'converted.rs').read_bytes()
    probe=(d/sub/'probe.rs').read_bytes()
    assert probe.startswith(old)
    suffix=probe[len(old):]
    assert suffix.count(b'fn main()')==1
    source += suffix.replace(b'fn main()',f'fn {name}()'.encode())
assert source.startswith(gen.read_bytes())
out.write_bytes(source)
PY
cat >> "$out/probe.rs" <<'RS'
fn main() {
    segment_reference();
    rk4_reference();
    println!("tau {}",TAU.to_bits());
    println!("maxdur {}",MAX_DURATION.to_bits());
    for f in [Form::Rest, Form::Under{decay:2.5,omega:3.0,x_cos:1.0,x_sin:2.0,v_cos:3.0,v_sin:4.0},
        Form::Critical{decay:0.125,x_const:1.0,x_lin:2.0,v_const:3.0,v_lin:4.0},
        Form::Over{slow:-0.5,fast:-2.0,x_slow:1.0,x_fast:2.0},
        Form::Under{decay:0.0,omega:3.0,x_cos:0.0,x_sin:0.0,v_cos:0.0,v_sin:0.0},
        Form::Over{slow:-0.0,fast:-2.0,x_slow:0.0,x_fast:0.0}] {
        println!("scale {}",time_scale(f).to_bits());
    }
    for (h,bits) in [(0,0),(u64::MAX,u32::MAX),(14695981039346656037,42),(1,0x80000000)] {
        println!("fnv {}",fnv(h,bits));
    }
}
RS
"$rustc" --edition=2024 -O "$out/probe.rs" -o "$out/rust-oracle" > "$out/rust-build.log" 2>&1
"$out/rust-oracle" > "$out/rust.stdout"
test "$(wc -l < "$out/rust.stdout")" -eq 62
diff -u "$out/blood.stdout" "$out/rust.stdout"
echo '62/62 exact rows reproduced on a single 19-declaration output from full Spring manifest (12 new rows)'
sha256sum "$generated" "$out/blood.stdout" "$out/rust.stdout"
