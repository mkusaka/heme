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
cargo install-git https://github.com/mkusaka/heme heme-wc --locked
```

Run the second command again with `--force` to update a tool. From a clone of this repository, use Cargo alone:

```sh
cargo install --path crates/heme-wc --locked
```

On x86-64, the default build runs on every CPU. To use AVX2, build for your own machine by setting `RUSTFLAGS` for either command:

```sh
RUSTFLAGS="-C target-cpu=native" cargo install-git https://github.com/mkusaka/heme heme-wc --locked
```

## Performance

<!-- benchmarks: written by benchmarks/summary.py -->
Heme divided by Blood: below 1 Heme needs less. Each number is the geometric mean over the workloads of a tool, with the smallest and the largest in parentheses. The last column divides by the original command, as it is installed on this machine, for the workloads that have one. The machine was busy (load 344), so there are no times: instructions and memory depend little on other work, times do.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 10 runs for each command, Heme at commit `0cf7676`, Blood v0.0.23. Every workload is in [benchmarks/RESULTS.md](benchmarks/RESULTS.md).

| Tool | Blood | Workloads | Instructions | Peak memory | Original | Instructions against it |
|---|---|---|---|---|---|---|
| hgrep | bgrep | 5 | 0.86 (0.80 to 0.92) | 0.76 (0.62 to 0.99) | rg 13.0.0 | 0.49 (0.26 to 0.84) |
| hfd | bfd | 4 | 0.87 (0.69 to 0.94) | 0.66 (0.59 to 0.70) | fd 10.4.2 | 0.63 (0.42 to 0.82) |
| hdu | bdu | 4 | 0.99 (0.97 to 1.01) | 0.71 (0.66 to 0.85) | du of macOS | 0.53 (0.48 to 0.56) |
| hjq | bjq | 4 | 0.68 (0.44 to 0.91) | 0.72 (0.47 to 0.99) | jq 1.8.2 | 0.09 (0.043 to 0.24) |
| hawk | bawk | 8 | 0.74 (0.40 to 1.10) | 0.68 (0.65 to 0.74) | awk of macOS | 0.027 (0.0041 to 0.18) |
| hcsv | bcsv | 4 | 0.81 (0.67 to 0.98) | 0.82 (0.81 to 0.85) | - | - |
| hdiff | bdiff | 4 | 0.95 (0.73 to 1.10) | 0.97 (0.93 to 0.99) | diff of macOS | 0.046 (0.046 to 0.047) |
| hsort | bsort | 4 | 1.00 (0.87 to 1.07) | 1.02 (0.97 to 1.08) | sort of macOS | 0.095 (0.044 to 0.23) |
| htoml | btoml | 6 | 1.02 (0.90 to 1.21) | 0.90 (0.72 to 1.08) | - | - |
| hpm | bpm | 2 | 0.80 (0.79 to 0.81) | 0.99 (0.99 to 1.00) | - | - |
| hbat | bbat | 4 | 0.93 (0.87 to 0.97) | 0.84 (0.72 to 0.96) | bat 0.22.1 | 0.0033 |
| hfzf | bfzf | 4 | 0.92 (0.86 to 0.98) | 0.97 (0.95 to 0.98) | fzf | 0.043 (0.028 to 0.066) |
| hhash | bhash | 3 | 0.95 (0.93 to 0.98) | 0.20 (0.0083 to 1.48) | sha256sum of macOS | 0.65 (0.50 to 0.84) |
| hloc | blood-loc | 2 | 0.98 (0.97 to 0.99) | 0.72 (0.68 to 0.76) | tokei 12.1.2 | 0.34 |
| hsd | blood-sd | 8 | 0.92 (0.78 to 1.28) | 0.77 (0.70 to 0.97) | - | - |
| hmd | bmd | 5 | 0.92 (0.88 to 0.98) | 0.85 (0.80 to 0.92) | - | - |
| hsed | bsed | 5 | 0.85 (0.61 to 0.93) | 0.92 (0.89 to 0.95) | sed of macOS | 0.07 (0.0095 to 0.94) |
| hsqlite | bsqlite | 11 | 0.77 (0.39 to 0.91) | 0.82 (0.69 to 1.13) | sqlite3 of macOS | 1.49 (0.28 to 13.61) |
| hwc | bwc | 4 | 0.88 (0.72 to 1.00) | 0.84 (0.84 to 0.85) | wc of macOS | 0.031 (0.017 to 0.056) |
| hbench | bbench | 2 | 0.78 (0.66 to 0.92) | 0.73 (0.67 to 0.80) | - | - |
| **Median of the tools** | | | **0.90** | **0.82** | | |
<!-- /benchmarks -->

## License

Released under the MIT License. Upstream copyright notices are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
