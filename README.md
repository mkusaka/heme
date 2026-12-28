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
Heme divided by Blood: below 1 Heme needs less. Each number is the geometric mean over the workloads of a tool, with the smallest and the largest in parentheses. The last column divides by the original command, as it is installed on this machine, for the workloads that have one. The machine was busy (load 112), so there are no times: instructions and memory depend little on other work, times do.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 10 runs for each command, Heme at commit `80b98fe`, Blood v0.0.23. Every workload is in [benchmarks/RESULTS.md](benchmarks/RESULTS.md).

| Tool | Blood | Workloads | Instructions | Peak memory | Original | Instructions against it |
|---|---|---|---|---|---|---|
| hgrep | bgrep | 5 | 0.91 (0.84 to 0.96) | 0.76 (0.62 to 0.99) | rg 13.0.0 | 0.51 (0.25 to 0.84) |
| hfd | bfd | 4 | 0.97 (0.96 to 0.97) | 0.76 (0.72 to 0.78) | fd 10.4.2 | 0.73 (0.61 to 0.86) |
| hdu | bdu | 4 | 0.99 (0.98 to 1.00) | 0.82 (0.78 to 0.93) | du of macOS | 0.59 (0.48 to 0.66) |
| hjq | bjq | 4 | 0.92 (0.87 to 0.97) | 0.89 (0.80 to 0.99) | jq 1.8.2 | 0.12 (0.041 to 0.37) |
| hawk | bawk | 8 | 0.95 (0.88 to 1.04) | 0.80 (0.77 to 0.84) | awk of macOS | 0.034 (0.0039 to 0.42) |
| hcsv | bcsv | 4 | 0.80 (0.71 to 0.92) | 0.84 (0.83 to 0.85) | - | - |
| hdiff | bdiff | 4 | 0.92 (0.79 to 1.00) | 0.98 (0.93 to 0.99) | diff of macOS | 0.042 (0.04 to 0.043) |
| hsort | bsort | 4 | 0.91 (0.80 to 0.97) | 0.97 (0.91 to 0.99) | sort of macOS | 0.085 (0.041 to 0.21) |
| htoml | btoml | 6 | 0.85 (0.81 to 0.92) | 0.93 (0.75 to 1.04) | - | - |
| hpm | bpm | 2 | 0.97 (0.96 to 0.98) | 0.93 (0.89 to 0.96) | - | - |
| hbat | bbat | 4 | 0.94 (0.91 to 1.01) | 0.89 (0.80 to 0.97) | bat 0.22.1 | 0.0031 |
| hfzf | bfzf | 4 | 0.86 (0.82 to 0.92) | 0.98 (0.97 to 0.99) | fzf | 0.041 (0.027 to 0.064) |
| hhash | bhash | 3 | 0.96 (0.93 to 1.00) | 0.90 (0.81 to 1.00) | sha256sum of macOS | 0.65 (0.55 to 0.76) |
| hloc | blood-loc | 2 | 0.98 (0.97 to 0.98) | 0.73 (0.69 to 0.76) | tokei 12.1.2 | 0.34 |
| hsd | blood-sd | 8 | 0.84 (0.65 to 0.95) | 0.97 (0.87 to 1.21) | - | - |
| hmd | bmd | 5 | 0.89 (0.86 to 0.96) | 0.95 (0.90 to 1.03) | - | - |
| hsed | bsed | 5 | 0.84 (0.59 to 0.95) | 0.93 (0.89 to 0.98) | sed of macOS | 0.07 (0.0092 to 0.93) |
| hsqlite | bsqlite | 11 | 0.72 (0.41 to 0.91) | 0.91 (0.71 to 1.16) | sqlite3 of macOS | 1.41 (0.28 to 11.20) |
| hwc | bwc | 4 | 0.92 (0.72 to 1.01) | 0.87 (0.87 to 0.87) | wc of macOS | 0.031 (0.017 to 0.055) |
| hbench | bbench | 2 | 0.79 (0.67 to 0.93) | 1.05 (0.91 to 1.20) | - | - |
| **Median of the tools** | | | **0.91** | **0.91** | | |
<!-- /benchmarks -->

## License

Released under the MIT License. Upstream copyright notices are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
