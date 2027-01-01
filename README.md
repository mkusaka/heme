# Heme

**Iron runs in our blood.**

Heme ports 20 command-line tools written in [Blood](https://github.com/anomalyco/blood) to Rust.

- Progress: [docs/STATUS.md](docs/STATUS.md)
- Compatibility checks: [conformance/](conformance/README.md)
- Experimental external Blood-to-Rust conversion: [pinned native conversion and paired verification](scripts/blood2rs/native/stage/DIRECT_CONVERSION.md) · [日本語](scripts/blood2rs/README.ja.md). This is a scoped converter, not a complete Switchblade implementation. Optional newer [compiler-evidence and scoped conversion experiments](scripts/blood2rs/README.md#optional-compiler-evidence-and-additional-scoped-conversion-experiments) are separate from that normal entry point.
- Performance: [below](#performance), and [how to measure](benchmarks/README.md)
- What the port taught us about both languages: [docs/blood-vs-rust.md](docs/blood-vs-rust.md)
- The same tools in a third language: [docs/blood-rust-grace.md](docs/blood-rust-grace.md)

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

## Updating Blood

Run `./scripts/update-blood.sh v0.0.28` with the desired release tag. It prepares a separate candidate under `target/blood-update/`, not an in-place rewrite. Review `report.json` and `update.patch` before applying anything. A nonzero exit can mean that a port needs human review even when CLI results match.

`blood2rs` translates syntax trees with local type inference, not just text substitutions. It does not handle all ownership choices, runtime functions or platform bindings. In particular, generating `hsqlite` updates the CLI, **not** the SQLite engine. See [the update procedure, limitations and recovery steps](scripts/blood2rs/README.md#updating-a-release).

## Performance

<!-- benchmarks: written by benchmarks/summary.py -->
![Instructions, peak memory, binary size and, where measured, CPU time of each tool, Heme beside Blood. The table below has the numbers.](benchmarks/charts/overview.svg)

Heme divided by Blood: below 1 Heme needs less. Each number is the geometric mean over the workloads of a tool, from the medians of all runs, with the smallest and the largest in parentheses. The last column divides by the original command, as it is installed on this machine, for the workloads that have one. Binary size is that of the file as each build leaves it. The machine was busy (load 14), so it gives no times: instructions and memory depend little on other work, times do.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 30 runs for each command, Heme at commit `6682277`, Blood v0.0.28. Every workload is in [benchmarks/RESULTS.md](benchmarks/RESULTS.md).

| Tool | Blood | Workloads | Instructions | Peak memory | Binary size | Original | Instructions against it |
|---|---|---|---|---|---|---|---|
| hgrep | bgrep | 5 | 0.95 (0.81 to 1.06) | 0.83 (0.70 to 0.99) | 0.93 | rg 13.0.0 | 0.50 (0.25 to 0.83) |
| hfd | bfd | 4 | 0.99 (0.99 to 0.99) | 0.79 (0.76 to 0.82) | 0.91 | fd 10.4.2 | 0.72 (0.60 to 0.85) |
| hdu | bdu | 4 | 1.00 (0.99 to 1.00) | 0.82 (0.77 to 0.92) | 0.91 | du of macOS | 0.59 (0.48 to 0.66) |
| hjq | bjq | 4 | 0.95 (0.89 to 0.98) | 0.92 (0.84 to 0.99) | 0.95 | jq 1.8.2 | 0.12 (0.041 to 0.31) |
| hawk | bawk | 8 | 0.95 (0.90 to 1.06) | 0.84 (0.81 to 0.89) | 0.84 | awk of macOS | 0.034 (0.0039 to 0.42) |
| hcsv | bcsv | 4 | 0.90 (0.87 to 0.94) | 0.82 (0.81 to 0.84) | 0.85 | - | - |
| hdiff | bdiff | 4 | 0.94 (0.86 to 1.00) | 0.97 (0.91 to 0.99) | 0.82 | diff of macOS | 0.041 (0.04 to 0.043) |
| hsort | bsort | 4 | 0.94 (0.87 to 0.97) | 0.98 (0.95 to 0.99) | 0.76 | sort of macOS | 0.083 (0.041 to 0.19) |
| htoml | btoml | 6 | 0.88 (0.82 to 0.94) | 0.94 (0.76 to 1.02) | 1.02 | - | - |
| hpm | bpm | 2 | 0.97 (0.95 to 0.99) | 0.93 (0.91 to 0.94) | 0.93 | - | - |
| hbat | bbat | 4 | 0.96 (0.95 to 1.01) | 0.89 (0.81 to 0.97) | 0.82 | bat 0.22.1 | 0.0031 |
| hfzf | bfzf | 4 | 0.91 (0.89 to 0.92) | 0.95 (0.93 to 0.97) | 0.84 | fzf | 0.041 (0.026 to 0.063) |
| hhash | bhash | 3 | 0.85 (0.62 to 1.01) | 0.88 (0.80 to 1.00) | 0.78 | sha256sum of macOS | 0.68 (0.55 to 0.84) |
| hloc | blood-loc | 2 | 1.00 (1.00 to 1.00) | 0.71 (0.70 to 0.72) | 0.85 | tokei 12.1.2 | 0.32 |
| hsd | blood-sd | 8 | 0.86 (0.68 to 1.04) | 0.94 (0.86 to 1.01) | 1.00 | - | - |
| hmd | bmd | 5 | 0.96 (0.92 to 1.02) | 0.91 (0.87 to 0.98) | 0.95 | - | - |
| hsed | bsed | 5 | 0.87 (0.60 to 1.03) | 0.93 (0.89 to 0.97) | 0.96 | sed of macOS | 0.057 (0.0092 to 0.54) |
| hsqlite | bsqlite | 11 | 0.82 (0.40 to 0.97) | 0.89 (0.75 to 0.95) | 1.02 | sqlite3 of macOS | 1.16 (0.28 to 6.55) |
| hwc | bwc | 4 | 0.93 (0.73 to 1.02) | 0.89 (0.88 to 0.89) | 0.79 | wc of macOS | 0.031 (0.017 to 0.056) |
| hbench | bbench | 2 | 0.81 (0.67 to 0.98) | 0.93 (0.88 to 0.98) | 0.83 | - | - |
| **Median of the tools** | | | **0.94** | **0.90** | **0.88** | | |
<!-- /benchmarks -->

## License

Released under the MIT License. Upstream copyright notices are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
