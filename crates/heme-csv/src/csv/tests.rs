//! The tests of `pkg/csv`, one for one, with the same input and expectations.
#[expect(
    clippy::needless_range_loop,
    reason = "keeps the shape of the original"
)]
mod csv_tests;
mod stream_cr_tests;
#[expect(
    clippy::needless_range_loop,
    reason = "keeps the shape of the original"
)]
mod stream_tests;
mod support;
