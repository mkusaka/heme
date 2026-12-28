# Heme

**Iron runs in our blood.**

Heme ports 20 command-line tools written in [Blood](https://github.com/anomalyco/blood) to Rust.

- Progress: [docs/STATUS.md](docs/STATUS.md)
- Compatibility checks: [conformance/](conformance/README.md)
- Performance: [below](#performance), and [how to measure](benchmarks/README.md)
- What the port taught us about both languages: [docs/blood-vs-rust.md](docs/blood-vs-rust.md)

## Install

Each tool is a separate crate and can be installed on its own. The tool `hNAME` is in the crate `heme-NAME`, for example `hwc` in `heme-wc`.

This repository uses the SHA-256 object format of Git, which `cargo install --git` [does not support yet](https://github.com/rust-lang/cargo/issues/14942).
Install [cargo-install-git](https://github.com/mkusaka/cargo-install-git) once, and use `cargo install-git` instead. It needs Git 2.29 or newer.

```sh
cargo install --git https://github.com/mkusaka/cargo-install-git --locked
```

Then install a tool. On x86-64, build it for your own processor, so that it uses AVX2 as Blood does:

```sh
RUSTFLAGS="-C target-cpu=native" cargo install-git https://github.com/mkusaka/heme heme-wc --locked
```

On ARM64, such as Apple silicon, no flag is needed:

```sh
cargo install-git https://github.com/mkusaka/heme heme-wc --locked
```

This command also works on x86-64. The program then runs on every such processor, also on old ones, but some tools are much slower: `hwc` took up to 5.4 times as long as Blood. See [Processors and AVX2](docs/blood-vs-rust.md#processors-and-avx2) for the measurements.

Add `--force` to update a tool. From a clone of this repository, use Cargo alone, on x86-64 with the same `RUSTFLAGS`:

```sh
cargo install --path crates/heme-wc --locked
```

## Performance

<!-- benchmarks: written by benchmarks/summary.py -->
![Instructions, peak memory, binary size and, where measured, CPU time of each tool, Heme beside Blood. The table below has the numbers.](benchmarks/charts/overview.svg)

Heme divided by Blood: below 1 Heme needs less. Each number is the geometric mean over the workloads of a tool, from the medians of all runs, with the smallest and the largest in parentheses. The last column divides by the original command, as it is installed on this machine, for the workloads that have one. Binary size is that of the file as each build leaves it. The machine was busy (load 130), so it gives no times: instructions and memory depend little on other work, times do. CPU time is that of the user and the system together, the median of 30 runs, on virtual machines of GitHub Actions. They share their processors with others, so a few percent mean nothing.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 30 runs for each command, Heme at commit `e997d0c`, Blood v0.0.23. Every workload is in [benchmarks/RESULTS.md](benchmarks/RESULTS.md).

| Tool | Blood | Workloads | Instructions | Peak memory | CPU time, Linux aarch64, Neoverse-N2 | CPU time, Linux x86_64, AMD EPYC 9V45 | Binary size | Original | Instructions against it |
|---|---|---|---|---|---|---|---|---|---|
| hgrep | bgrep | 5 | 0.88 (0.71 to 0.97) | 0.78 (0.65 to 0.99) | 0.78 (0.63 to 0.90) | 0.86 (0.80 to 0.93) | 0.86 | rg 13.0.0 | 0.51 (0.25 to 0.90) |
| hfd | bfd | 4 | 0.93 (0.82 to 1.07) | 0.76 (0.73 to 0.78) | 0.93 (0.90 to 0.96) | 0.95 (0.91 to 0.98) | 0.85 | fd 10.4.2 | 0.82 (0.70 to 1.03) |
| hdu | bdu | 4 | 0.98 (0.93 to 1.03) | 0.82 (0.77 to 0.92) | 0.98 (0.96 to 0.99) | 0.99 (0.98 to 1.00) | 0.87 | du of macOS | 0.58 (0.48 to 0.71) |
| hjq | bjq | 4 | 0.92 (0.88 to 0.97) | 0.89 (0.80 to 0.99) | 0.96 (0.93 to 1.04) | 0.98 (0.92 to 1.09) | 0.91 | jq 1.8.2 | 0.12 (0.041 to 0.36) |
| hawk | bawk | 8 | 0.95 (0.88 to 1.04) | 0.80 (0.77 to 0.84) | 0.94 (0.80 to 1.03) | 0.91 (0.79 to 1.02) | 0.80 | awk of macOS | 0.034 (0.0039 to 0.42) |
| hcsv | bcsv | 4 | 0.80 (0.71 to 0.92) | 0.84 (0.83 to 0.86) | 0.85 (0.78 to 0.93) | 0.82 (0.68 to 1.01) | 0.81 | - | - |
| hdiff | bdiff | 4 | 0.91 (0.78 to 1.00) | 0.97 (0.93 to 0.99) | 0.93 (0.78 to 1.01) | 0.94 (0.86 to 1.01) | 0.79 | diff of macOS | 0.041 (0.04 to 0.043) |
| hsort | bsort | 4 | 0.91 (0.80 to 0.97) | 0.98 (0.94 to 1.01) | 0.95 (0.88 to 1.06) | 0.97 (0.88 to 1.08) | 0.74 | sort of macOS | 0.085 (0.041 to 0.21) |
| htoml | btoml | 6 | 0.85 (0.80 to 0.92) | 0.93 (0.76 to 1.00) | 0.87 (0.82 to 0.89) | 0.77 (0.70 to 0.88) | 0.97 | - | - |
| hpm | bpm | 2 | 0.96 (0.95 to 0.98) | 0.93 (0.92 to 0.94) | 0.98 (0.98 to 0.99) | 0.98 (0.97 to 0.99) | 0.86 | - | - |
| hbat | bbat | 4 | 0.94 (0.91 to 1.01) | 0.88 (0.78 to 0.97) | 0.93 (0.87 to 1.00) | 0.85 (0.76 to 0.95) | 0.83 | bat 0.22.1 | 0.0031 |
| hfzf | bfzf | 4 | 0.86 (0.83 to 0.92) | 0.98 (0.97 to 0.99) | 0.96 (0.95 to 0.99) | 0.97 (0.94 to 0.99) | 0.82 | fzf | 0.04 (0.027 to 0.061) |
| hhash | bhash | 3 | 0.98 (0.93 to 1.00) | 0.89 (0.82 to 1.00) | 0.96 (0.91 to 1.00) | 0.99 (0.96 to 1.02) | 0.74 | sha256sum of macOS | 0.55 (0.55 to 0.55) |
| hloc | blood-loc | 2 | 0.99 (0.98 to 1.01) | 0.74 (0.71 to 0.76) | 0.98 (0.98 to 0.98) | 1.03 (1.02 to 1.03) | 0.81 | tokei 12.1.2 | 0.42 |
| hsd | blood-sd | 8 | 0.84 (0.66 to 0.95) | 0.94 (0.87 to 1.01) | 0.86 (0.70 to 0.99) | 0.97 (0.89 to 1.03) | 0.96 | - | - |
| hmd | bmd | 5 | 0.89 (0.86 to 0.96) | 0.94 (0.91 to 0.99) | 0.89 (0.87 to 0.92) | 0.85 (0.81 to 0.89) | 0.98 | - | - |
| hsed | bsed | 5 | 0.84 (0.59 to 0.95) | 0.92 (0.89 to 0.95) | 0.85 (0.59 to 0.97) | 0.95 (0.89 to 0.97) | 0.94 | sed of macOS | 0.07 (0.0093 to 0.93) |
| hsqlite | bsqlite | 11 | 0.73 (0.42 to 0.89) | 0.88 (0.76 to 0.94) | 0.66 (0.30 to 0.91) | 0.70 (0.37 to 1.19) | 0.96 | sqlite3 of macOS | 1.38 (0.28 to 11.25) |
| hwc | bwc | 4 | 0.92 (0.73 to 1.01) | 0.87 (0.87 to 0.87) | 0.89 (0.74 to 0.98) | 1.13 (1.02 to 1.25) | 0.76 | wc of macOS | 0.031 (0.017 to 0.056) |
| hbench | bbench | 2 | 0.78 (0.67 to 0.91) | 1.06 (0.92 to 1.23) | 0.99 (0.98 to 1.00) | 0.98 (0.98 to 0.98) | 0.84 | - | - |
| **Median of the tools** | | | **0.91** | **0.89** | **0.93** | **0.96** | **0.85** | | |
<!-- /benchmarks -->

## License

Released under the MIT License. Upstream copyright notices are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
