//! The tests of `apps/bcsv`, one for one, with the same input and expectations.
#[expect(
    clippy::needless_range_loop,
    clippy::same_item_push,
    clippy::too_many_arguments,
    clippy::vec_init_then_push,
    reason = "keeps the shape of the original"
)]
mod bcsv_tests;
mod cli_path_fidelity_tests;
mod support;
