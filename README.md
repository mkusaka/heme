# Heme

**Iron runs in our blood.**

Heme ports 20 command-line tools written in [Blood](https://github.com/anomalyco/blood) to Rust.

- Progress: [docs/STATUS.md](docs/STATUS.md)
- Compatibility checks: [conformance/](conformance/README.md)
- Performance measurements: [benchmarks/](benchmarks/README.md)

Each tool is a separate crate and can be installed on its own, for example with `cargo install --path crates/heme-wc`.
On x86-64, the default build runs on every CPU. To use AVX2, build for your own machine:

```sh
RUSTFLAGS="-C target-cpu=native" cargo install --path crates/heme-wc
```

Released under the MIT License. Upstream copyright notices are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
