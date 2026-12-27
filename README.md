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
Heme divided by Blood: below 1 Heme needs less. Each number is the geometric mean over the workloads of a tool, with the smallest and the largest in parentheses. The last column divides by the original command, as it is installed on this machine, for the workloads that have one. The machine was busy (load 195), so there are no times: instructions and memory depend little on other work, times do.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 10 runs for each command, Heme at commit `d418abf`, Blood v0.0.23. Every workload is in [benchmarks/RESULTS.md](benchmarks/RESULTS.md).

| Tool | Blood | Workloads | Instructions | Peak memory | Original | Instructions against it |
|---|---|---|---|---|---|---|
| hgrep | bgrep | 5 | 0.91 (0.85 to 0.96) | 0.77 (0.65 to 0.99) | rg 13.0.0 | 0.52 (0.26 to 0.83) |
| hfd | bfd | 4 | 0.78 (0.68 to 0.91) | 0.66 (0.60 to 0.69) | fd 10.4.2 | 0.62 (0.46 to 0.82) |
| hdu | bdu | 4 | 0.99 (0.98 to 1.01) | 0.69 (0.65 to 0.81) | du of macOS | 0.61 (0.48 to 0.73) |
| hjq | bjq | 4 | 0.68 (0.44 to 0.91) | 0.72 (0.47 to 0.99) | jq 1.8.2 | 0.09 (0.043 to 0.24) |
| hawk | bawk | 8 | 0.95 (0.88 to 1.04) | 0.81 (0.77 to 0.84) | awk of macOS | 0.034 (0.0039 to 0.42) |
| hcsv | bcsv | 4 | 0.79 (0.71 to 0.92) | 0.84 (0.83 to 0.86) | - | - |
| hdiff | bdiff | 4 | 0.95 (0.73 to 1.11) | 0.97 (0.92 to 0.99) | diff of macOS | 0.046 (0.045 to 0.046) |
| hsort | bsort | 4 | 0.90 (0.79 to 0.97) | 0.98 (0.91 to 1.01) | sort of macOS | 0.085 (0.041 to 0.21) |
| htoml | btoml | 6 | 1.02 (0.90 to 1.21) | 0.89 (0.72 to 0.99) | - | - |
| hpm | bpm | 2 | 0.84 (0.83 to 0.85) | 1.01 (1.00 to 1.01) | - | - |
| hbat | bbat | 4 | 0.94 (0.91 to 1.01) | 0.89 (0.80 to 0.97) | bat 0.22.1 | 0.0031 |
| hfzf | bfzf | 4 | 0.93 (0.87 to 0.99) | 0.97 (0.95 to 0.98) | fzf | 0.044 (0.029 to 0.067) |
| hhash | bhash | 3 | 0.94 (0.92 to 0.97) | 0.20 (0.0083 to 1.50) | sha256sum of macOS | 0.62 (0.50 to 0.76) |
| hloc | blood-loc | 2 | 0.97 (0.96 to 0.97) | 0.70 (0.67 to 0.74) | tokei 12.1.2 | 0.35 |
| hsd | blood-sd | 8 | 0.92 (0.79 to 1.27) | 0.78 (0.69 to 0.97) | - | - |
| hmd | bmd | 5 | 0.89 (0.86 to 0.95) | 0.93 (0.88 to 0.99) | - | - |
| hsed | bsed | 5 | 0.84 (0.59 to 0.95) | 0.92 (0.89 to 0.95) | sed of macOS | 0.07 (0.0092 to 0.93) |
| hsqlite | bsqlite | 11 | 0.73 (0.46 to 0.91) | 0.91 (0.74 to 1.15) | sqlite3 of macOS | 1.42 (0.28 to 11.13) |
| hwc | bwc | 4 | 0.88 (0.72 to 0.98) | 0.84 (0.84 to 0.85) | wc of macOS | 0.03 (0.017 to 0.055) |
| hbench | bbench | 2 | 0.78 (0.66 to 0.91) | 0.74 (0.67 to 0.81) | - | - |
| **Median of the tools** | | | **0.91** | **0.84** | | |
<!-- /benchmarks -->

## License

Released under the MIT License. Upstream copyright notices are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
