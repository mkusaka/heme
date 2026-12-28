# Benchmarks

`run.py` first checks that the original, Blood, and Heme outputs are equivalent. It then measures them with [hyperfine](https://github.com/sharkdp/hyperfine) 2 or later (`--hyperfine` or `HYPERFINE` selects another binary): wall, user, and system time, peak RSS, and, where hardware counters are available, instructions. Instruction counts barely depend on the machine's load.

```sh
cargo build --release
scripts/build-blood.sh .blood hwc
export HEME_BLOOD_BIN=$PWD/.blood/bin
python3 benchmarks/run.py hwc --out results.json
```

To publish, measure all tools with a clean working tree and let `summary.py` write [RESULTS.md](RESULTS.md), the charts in `charts/`, and the table and chart in the README of the repository. Never edit any of them by hand. It leaves the times out if the machine was busy.

```sh
python3 benchmarks/run.py hgrep hfd hdu hjq hawk hcsv hdiff hsort htoml hpm hbat hfzf hhash hloc hsd hmd hsed hsqlite hwc hbench --runs 30 --rounds 10 --out results.json
python3 benchmarks/summary.py results.json
```

The commands take turns, `--rounds` times with a few runs each. This matters on a busy Mac, where the instructions of one and the same command fall into two groups up to 40 % apart. When all runs of a command came one after the other, `hgrep walk-literal` measured 1.23 times those of Blood in 30 runs, and 0.95 in turns.

`--times FILE...` takes the CPU time from other machines that did nothing else, such as those of GitHub Actions. Give it the results of several rounds. Those with the same system and processor count as one, and the median of all runs is used. The sources have to be the same as those of `results.json`.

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

- A workload where Blood exits with 2 or more is a failure, because it would time an error. Set `exit = true` if that is intended.
- A workload where Heme and Blood differ is recorded as a failure and not measured. If only the original differs, it is left out and the row says so.
- Instructions of child processes are not counted. An original that needs a shell must replace it: `sh -c "exec fzf ... < file"`.
- Keep results where Heme is slower. Take publishable measurements on an otherwise idle machine; never publish CI numbers.
- System call counts, cold-cache runs, and multi-core scaling are not covered yet.
