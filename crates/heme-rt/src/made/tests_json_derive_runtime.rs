//! Translated from `std.tests.json_derive_runtime`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json/derive_runtime_tests.blood
#[test]
#[cfg(test)]
fn lookup_table_returns_none_on_malformed_headers_bad_offsets_and_full_slot_arrays() {
    rt::testing::check(|| {
        // 1 + (1 << 12) + 2 bytes: slot 0 maps to offset 0 (empty key, slot 0, hash 0), so log2_cap 11
        // would decode cleanly past the truncation check if the MAX_LOG2 guard were removed. Also cover
        // shift-width boundaries (log2_cap + 1 >= 64).
        // 1 + (1 << 12) + 2 bytes: slot 0 maps to offset 0 (empty key, slot 0, hash 0), so log2_cap 11
        // would decode cleanly past the truncation check if the MAX_LOG2 guard were removed. Also cover
        // shift-width boundaries (log2_cap + 1 >= 64).
        let mut bad_log2: [u8; 4099] = [0u8; 4099];
        bad_log2[1] = 1;
        for &cap in [11u8, 63u8, 255u8].iter() {
            bad_log2[0] = cap;
            assert!(matches!(rt::json_derive_table_find(&bad_log2, b""), None));
            assert!(matches!(rt::json_derive_table_text(&bad_log2, 0), None));
        }
        let truncated: [u8; 5] = [1, 0, 0, 0, 0];
        assert!(matches!(rt::json_derive_table_find(&truncated, b""), None));
        assert!(matches!(rt::json_derive_table_text(&truncated, 0), None));
        let bad_offset: [u8; 8] = [1, 99, 0, 99, 0, 1, 0, b'a'];
        assert!(matches!(
            rt::json_derive_table_find(&bad_offset, b"a"),
            None
        ));
        let full: [u8; 8] = [1, 1, 0, 1, 0, 1, 0, b'a'];
        assert!(rt::json_derive_table_find(&full, b"a") == Some(0));
        assert!(matches!(rt::json_derive_table_find(&full, b"b"), None));
        Ok(())
    });
}
