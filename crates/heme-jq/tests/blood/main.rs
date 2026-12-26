//! Blood's own tests for `bjq`, one for one, with the same inputs and expectations. The names are
//! those of the originals; the test map is in `docs/tools/hjq.md`.
// The cases keep the form of the originals.
#![allow(clippy::comparison_to_empty)]
mod builtins;
mod cli;
mod cli_path_fidelity;
mod engine;
mod execution;
mod fast_array_whole;
mod language;
mod path;
mod path_generator;
mod perf_mode_b;
mod read_origin;
mod stdlib;
mod support;
