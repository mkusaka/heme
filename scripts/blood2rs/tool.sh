# tool.sh TOOL [check|test|build]: translates one tool next to this directory and checks it there.
#
# Copy a whole snapshot (blood2rs, heme-rt, regex) to a directory of your own first: this writes to ../TOOL and to
# ../heme-rt/src/made. The functions of std that TOOL uses are added to ../heme-rt. Results are in ../TOOL/log/.
set -e
B=$(cd "$(dirname "$0")" && pwd); D=$(dirname "$B"); T=$1; O=$D/$T; mkdir -p $O/src $O/log
cd $B; python3 gen.py $T $O/src 2>&1 | grep -v "without signatures" > $O/log/gen.txt; sed '/^---/,$d' $O/log/gen.txt
python3 genrt.py $D/heme-rt $D/regex/src/used.txt $O/src/used.txt $D/heme-rt/used/*.txt 2>&1 | grep -v "without signatures" > $O/log/genrt.txt; grep -v "from the program" $O/log/genrt.txt | head -40
L=heme_$(echo $T | sed 's/^h//')
if [ ! -f $O/Cargo.toml ]; then
cat > $O/Cargo.toml <<E2
[package]
name = "$(echo $L | tr _ -)"
version = "0.1.0"
edition = "2024"
autobins = false
[workspace]
[lib]
name = "$L"
path = "src/root.rs"
doctest = false
[[bin]]
name = "$T"
path = "src/bin.rs"
[dependencies]
heme-rt = { path = "../heme-rt" }
heme-regex = { path = "../regex" }
libc = "0.2"
[profile.dev]
opt-level = 1
[profile.release]
overflow-checks = true
lto = "fat"
codegen-units = 1
E2
sed "s/bsed/$T/; s/hsed/$T/" $B/root.rs.in > $O/src/root.rs
printf '//! `%s`, translated from Blood.\n#![cfg_attr(not(test), no_main)]\nheme_rt::main!(%s::main);\n' $T $L > $O/src/bin.rs
fi
case $2 in
check) c="cargo check --all-targets --message-format short";;
test) c="cargo nextest run --no-fail-fast --test-threads 2";;
build) c="cargo build --release";;
*) exit 0;;
esac
printf 'cd %s; export CARGO_TARGET_DIR=%s CARGO_BUILD_JOBS=2; %s > %s 2>&1\n' $O $D/target "$c" $O/log/$2.txt > $O/log/run.sh
${B2R_QUEUE:-} sh $O/log/run.sh || true
grep -E '(: |^)error|Summary|^ +FAIL|Finished' $O/log/$2.txt | cut -c1-230 | head -60
