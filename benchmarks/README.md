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

The commands take turns, `--rounds` times with a few runs each, and the medians are compared. Both matter on a busy Mac: the system then needs up to half more instructions for the same calls. In `hgrep walk-literal`, where nearly all time goes to the system, 29 of 30 runs of Blood needed 5,200 to 6,300 million instructions and one met a quiet moment with 4,200. The least of the runs made Heme look 1.23 times as expensive; the medians say 0.97.

On macOS the instructions of `hfd` jump between two levels, 2,000 and 2,900 million for `glob-with-ignore-rules`, for Heme and Blood alike; the reason is not known. The median of 30 runs then says little about the programs: it has been 0.98 and 1.33 with nothing changed. The published numbers of `hfd` for macOS are therefore the medians of 90 runs, three times 30, with none left out.

`--times FILE...` takes the CPU time from other machines that did nothing else, such as those of GitHub Actions. Give it the results of several rounds. Those with the same system and processor count as one, and the median of all runs is used. The sources have to be the same as those of `results.json`.

`--save` keeps the measured values in `data/`, one file for each machine. The published tables and charts can be made again from them, for example after a change of [charts.py](charts.py):

```sh
# The saved Linux times are from v0.0.25, not the v0.0.28 macOS run.
python3 benchmarks/summary.py benchmarks/data/macos-*.json
benchmarks/png.sh DIR             # the charts as PNG, with rsvg-convert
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

- A workload where Blood exits with 2 or more is a failure, because it would time an error. Set `exit = true` if that is intended.
- A workload where Heme and Blood differ is recorded as a failure and not measured. If only the original differs, it is left out and the row says so.
- Instructions of child processes are not counted. An original that needs a shell must replace it: `sh -c "exec fzf ... < file"`.
- Keep results where Heme is slower. Take publishable measurements on an otherwise idle machine; never publish CI numbers.
- System call counts, cold-cache runs, and multi-core scaling are not covered yet.

## Patterns

`patterns/` has 17 small functions in Blood, in plain Rust and in idiomatic Rust, for the table in [docs/blood-vs-rust.md](../docs/blood-vs-rust.md#the-same-work-in-blood-in-plain-rust-and-in-idiomatic-rust). `run.py` in it builds, compares and measures them. It needs the compiler of Blood and no crate, and nothing else depends on it. `patterns/grace` has them in Grace; [grace/bench/patterns.py](../grace/bench/patterns.py) compares the three languages.
