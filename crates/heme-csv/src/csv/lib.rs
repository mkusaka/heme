//! RFC 4180 CSV and TSV: a port of Blood's `pkg/csv`.
//!
//! Records can be read from a whole buffer ([`scan_all`], [`for_each_row`],
//! [`count_rows`]), one by one ([`Cursor`]), or from chunks of any size
//! ([`StreamReader`]). All of them share one block scanner and one exact
//! grammar, so they agree on every byte, line and error.
mod count;
mod cursor;
mod escape;
mod grammar;
mod mode;
mod project;
mod record;
mod rows;
mod scan;
pub mod simd;
mod stream;
#[cfg(test)]
mod tests;
mod types;
mod write;

pub use count::{count_rows, count_rows_prefix, index_rows_prefix};
pub use cursor::{Cursor, for_each_record, parse_record, parse_row};
pub use escape::{unescape_into, unescape_to_slice};
pub use project::{PlainSink, QuotedSink};
pub use record::OwnedRecord;
pub use rows::{fold_all, fold_rows, for_each_row, scan_all, scan_rows};
pub use stream::{StreamReader, StreamStep, chunk_cut};
pub use types::{
    CountResult, Error, FieldSink, FieldSpan, NoopSink, Options, Problem, Quoting, Result, Row,
    RowSink, ScanStats, bom_len,
};
pub use write::{needs_quotes, write_field, write_record, write_row, write_span};
