//! The SQL engine, under the name that the translated command has for it.
pub use heme_sqlite_engine::*;

/// The database that the tests of the engine and of this crate share.
#[cfg(test)]
pub fn fixture_basic() -> &'static [u8] {
    include_bytes!("../tests/fixtures/basic.db")
}
