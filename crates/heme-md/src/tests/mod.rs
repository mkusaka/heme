//! Blood's own tests, one Rust test for each, under names derived from the originals. The files
//! follow pkg/md/*_tests.blood and pkg/ansi/scan_tests.blood; `kit` maps the names they use.
pub mod kit;
mod trace;

mod block;
mod entity;
mod gfm;
mod inline;
#[expect(
    clippy::needless_range_loop,
    reason = "kept close to the original loops"
)]
mod md;
mod raw;
mod reference;
#[expect(
    clippy::needless_range_loop,
    clippy::too_many_arguments,
    clippy::if_same_then_else,
    reason = "kept close to the original loops, signatures and case order"
)]
mod render_ansi;
#[expect(
    clippy::needless_range_loop,
    reason = "kept close to the original loops"
)]
mod scan;
