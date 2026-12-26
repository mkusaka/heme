# Benchmarks

`run.py` first checks that the original, Blood, and Heme outputs are equivalent. It then runs them in turns and measures wall, user, and system time and peak RSS for each launch.

```sh
cargo build --release
scripts/build-blood.sh .blood hwc
export HEME_BLOOD_BIN=$PWD/.blood/bin
python3 benchmarks/run.py hwc --out results.json
```

Workloads live in `workloads/<binary>.toml`:

```toml
# Creates the inputs. Runs once in an empty working directory.
setup = "seq 1 5000000 > nums.txt"

[[workload]]
name = "lines"
args = ["-l", "nums.txt"]
original = ["wc", "-l", "nums.txt"]   # omit if there is no counterpart
compare = "trim"                       # exact (default) / trim / sort / none
# compare = "none" requires a reason
```

- A workload whose outputs differ is recorded as a failure and not measured.
- Keep results where Heme is slower. Take publishable measurements on an otherwise idle machine; never publish CI numbers.
- System call counts, cold-cache runs, and multi-core scaling are not covered yet.
