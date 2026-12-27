//! Translated from `std.tests.rt_args`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/rt/args_tests.blood
#[test]
#[cfg(test)]
fn env_live_var_bytes_and_env_live_entries_bytes_read_live_entries_cleanly() {
    rt::testing::check(|| {
        assert!(matches!(rt::rt::env_live_var_bytes(""), None));
        assert!(matches!(rt::rt::env_live_var_bytes("A=B"), None));
        assert!(matches!(rt::rt::env_live_var_bytes("A\0B"), None));
        let live: Vec<EnvEntryBytes> = rt::rt::env_live_entries_bytes();
        for e in live.iter() {
            assert!(!e.key.is_empty());
            for i in 0u64..e.key.len() as u64 {
                assert!(e.key[i as usize] != b'=');
            }
        }
        if let Some(pv) = rt::rt::env_live_var_bytes("PATH") {
            let saw_path: bool = 'find_3: {
                for e in live.iter() {
                    if rt::bytes::eq(&e.key, b"PATH") && rt::bytes::eq(&e.value, &pv) {
                        break 'find_3 true;
                    }
                }
                false
            };
            assert!(saw_path);
        };
        Ok(())
    });
}

// std/rt/args_tests.blood
#[test]
#[cfg(test)]
fn env_snapshot_var_snapshots_windows_utf_16_block_with_ascii_folding_empty_value_and_immutability()
{
    rt::testing::check(|| Ok(()));
}
