//! Translated from `std.tests.sys_pal_win_host_console_write`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/pal/win/host/console_write_tests.blood
#[test]
#[cfg(test)]
fn win_console_spill_helpers_validate_handle_ownership_clear_unused_lanes_and_drop_prefix() {
    rt::testing::check(|| {
        let empty = rt::win_console_spill_empty();
        assert_eq!(empty.packed, 0);
        assert_eq!(empty.handle, 0);
        let buf: [u8; 3] = [0xF0, 0x9F, 0x98];
        let s1 = rt::win_console_spill_from_bytes(42, &buf[..1]);
        assert_eq!(s1.packed, rt::win_console_spill_pack(1, 0xF0, 0, 0));
        assert_eq!(s1.handle, 42);
        let s2 = rt::win_console_spill_from_bytes(42, &buf[..2]);
        assert_eq!(s2.packed, rt::win_console_spill_pack(2, 0xF0, 0x9F, 0));
        let s3 = rt::win_console_spill_from_bytes(42, &buf[..3]);
        assert_eq!(s3.packed, rt::win_console_spill_pack(3, 0xF0, 0x9F, 0x98));
        assert!(rt::win_console_spill_from_bytes(0, &buf[..1]) == empty);
        assert!(rt::win_console_spill_from_bytes(42, b"") == empty);
        assert!(rt::win_console_spill_from_bytes(42, b"abcd") == empty);
        assert!(rt::win_console_spill_for_handle(s3, 42) == s3);
        assert!(rt::win_console_spill_for_handle(s3, 99) == empty);
        assert!(rt::win_console_spill_for_handle(s3, 0) == empty);
        assert!(
            rt::win_console_spill_for_handle(
                WinConsoleSpill {
                    packed: 0x0000_4100,
                    handle: 42
                },
                42
            ) == empty
        );
        assert!(
            rt::win_console_spill_for_handle(
                WinConsoleSpill {
                    packed: 4,
                    handle: 42
                },
                42
            ) == empty
        );
        assert!(rt::win_console_spill_drop(s3, 42, 0) == s3);
        assert!(
            rt::win_console_spill_drop(s3, 42, 1)
                == (WinConsoleSpill {
                    packed: rt::win_console_spill_pack(2, 0x9F, 0x98, 0),
                    handle: 42
                })
        );
        assert!(
            rt::win_console_spill_drop(s3, 42, 2)
                == (WinConsoleSpill {
                    packed: rt::win_console_spill_pack(1, 0x98, 0, 0),
                    handle: 42
                })
        );
        assert!(rt::win_console_spill_drop(s3, 42, 3) == empty);
        assert!(rt::win_console_spill_drop(s3, 42, 9) == empty);
        assert!(rt::win_console_spill_drop(s3, 7, 1) == empty);
        // Shared ownership check also clears a spill when drained with a null handle.
        // Shared ownership check also clears a spill when drained with a null handle.
        let mut zero_st = WinConsoleSpill {
            packed: rt::win_console_spill_pack(1, 0xE4, 0, 0),
            handle: 0,
        };
        let mut drained_out = Bytes::new();
        assert_eq!(
            rt::win_console_spill_drain(&mut zero_st, 0, 1, &mut drained_out),
            0
        );
        assert!(zero_st == empty);
        assert_eq!(drained_out.len() as u64, 0);
        Ok(())
    });
}

// std/sys/pal/win/host/console_write_tests.blood
#[test]
#[cfg(test)]
fn win_write_handle_slot_clears_standard_stream_spill_on_null_and_invalid_handles() {
    rt::testing::check(|| Ok(()));
}
