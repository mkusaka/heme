//! Translated from `std.tests.json_writer`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json/writer_tests.blood
#[cfg(test)]
impl rt::Json for BadUtf8 {
    fn to_json(&self, out: &mut [u8], at: &mut u64) {
        if *at + 3 <= out.len() as u64 {
            out[*at as usize] = b'"';
            out[(*at + 1) as usize] = 0xff;
            out[(*at + 2) as usize] = b'"';
        }
        *at += 3;
    }
    fn from_json(_bytes: &[u8], _at: &mut u64) -> Result<BadUtf8, Bad> {
        Ok(BadUtf8 {})
    }
    fn from_json_at(_bytes: &[u8], _at: &mut u64, _depth: u64) -> Result<BadUtf8, Bad> {
        Ok(BadUtf8 {})
    }
    fn absent() -> Result<BadUtf8, Bad> {
        Ok(BadUtf8 {})
    }
}
