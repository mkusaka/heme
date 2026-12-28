//! The SQL engine. It has its own runtime, so its texts become `Str` here.
pub use heme_sqlite_engine::*;

use crate::rt::Str;

pub fn error_text(e: Error) -> Str {
    Str::from(heme_sqlite_engine::error_text(e).as_str())
}
pub fn plan_text(p: Plan) -> Str {
    Str::from(heme_sqlite_engine::plan_text(p).as_str())
}

/// The database that the tests of the engine and of this crate share.
#[cfg(test)]
pub fn fixture_basic() -> &'static [u8] {
    include_bytes!("../tests/fixtures/basic.db")
}
