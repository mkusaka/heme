# The tools in Grace

Sixteen Blood tools, ported to [Grace](https://github.com/egoist/grace) 0.2.12 to compare the languages. [Blood, Rust and Grace](../docs/blood-rust-grace.md) tells what came of it, [RESULTS.md](RESULTS.md) has the numbers.

**They are an experiment, not programs to use.** They read their input whole, run one thread, and guess the reasons of errors. Use Heme.

![CPU time, memory and binary size of Grace, Rust and Blood](chart.svg)

- `hNAME/src`: the ports. `main.grace` is the program; files with `test` in their name are tests for `grace test`.
- `bugs/`: small programs that Grace 0.2.12 compiles and that then do the wrong thing.
- `bench/`: `run.py` measures, `inputs.py` makes the inputs, `launch.c` starts a program from a small process, `summary.py` writes the tables and the chart, `patterns.py` measures the [seventeen small functions](../benchmarks/patterns).
- `get.sh` fetches the pinned compiler, `build.sh` builds the ports. They need `clang`.

The conformance cases of Heme are used for them as well: `heme-conformance --live --heme-dir DIR/on hwc`.
