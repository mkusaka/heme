//! The tests of `apps/bfd` and `pkg/git/index`, ported one by one. Each names the original in its comment.

#![allow(
    clippy::assertions_on_constants,
    clippy::bool_comparison,
    clippy::comparison_to_empty,
    clippy::len_zero,
    clippy::needless_borrows_for_generic_args,
    clippy::needless_range_loop,
    clippy::useless_vec,
    clippy::vec_init_then_push,
    reason = "the tests stay comparable with Blood's, line by line"
)]

mod exec;
mod git_index;
pub(crate) mod host;
mod listing;
mod output;
mod owner;
mod pattern;
mod support;
mod tracked;
mod walk;
