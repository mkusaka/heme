//! The tests of `apps/bgrep`, translated file by file.
// The inputs are built the way Blood's tests build them.
#![allow(
    clippy::same_item_push,
    clippy::vec_init_then_push,
    clippy::field_reassign_with_default
)]
#![allow(
    clippy::explicit_counter_loop,
    clippy::while_let_loop,
    clippy::assertions_on_constants
)]
#![allow(
    clippy::enum_variant_names,
    clippy::manual_find,
    clippy::sliced_string_as_bytes
)]
#![allow(
    clippy::manual_memcpy,
    clippy::manual_clamp,
    clippy::needless_late_init
)]

use crate::*;

mod alt_perf;
mod binary;
mod cli_path_fidelity;
mod compression;
mod count_simd;
mod fragments;
mod glob_not;
mod l1_bgrep_fast;
mod matching;
mod output;
mod parallel;
mod support;
mod test_helpers;
mod types;
mod verify;
mod walk;

use binary::*;
use matching::*;
use output::*;
use support::*;
use test_helpers::*;
use walk::*;
