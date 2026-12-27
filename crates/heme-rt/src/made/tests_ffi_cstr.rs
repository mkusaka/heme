//! Translated from `std.tests.ffi_cstr`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/ffi/cstr_tests.blood
#[test]
#[cfg(test)]
fn cstr_from_bytes_and_cstr_from_str_reject_interior_nul_at_first_offset_across_swar_simd_boundaries()
 {
    rt::testing::check(|| {
        let offsets: [u64; 14] = [0, 1, 7, 8, 15, 31, 32, 63, 64, 127, 128, 160, 256, 299];
        for &pos in offsets.iter() {
            let mut buf: Vec<u8> = vec![97; 300];
            buf[pos as usize] = 0;
            if pos + 20 < 300 {
                buf[(pos + 20) as usize] = 0;
            }
            let got_bytes: u64 = match 'try_2: {
                let _ = match rt::CStr::from_bytes(&buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(999)
            } {
                Ok(v) => v,
                Err(Malformed { at }) => at,
            };
            let s: Str = rt::text::from_utf8(&buf)?;
            let got_str: u64 = match 'try_3: {
                let _ = match rt::CStr::from_str(&s) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(999)
            } {
                Ok(v) => v,
                Err(Malformed { at }) => at,
            };
            assert!(got_bytes == pos && got_str == pos);
        }
        Ok(())
    });
}
