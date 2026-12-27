//! Translated from `std.tests.mem_mmap_table`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/mem/mmap_table_tests.blood
#[test]
#[cfg(test)]
fn readmap_advise_handles_all_advice_hints_on_mapped_empty_and_in_memory_maps() {
    rt::testing::check(|| {
        let empty: ReadMap = rt::ReadMap::empty();
        let end_1__ = 'defer_1: {
            match rt::mmap_table_tests::advise_all(&empty) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut mem_bytes: Bytes = Bytes::new();
            rt::push_bytes(&mut mem_bytes, "in-memory-view".as_bytes());
            let from_b: ReadMap = rt::ReadMap::from_bytes(mem_bytes);
            let end_2__ = 'defer_2: {
                match rt::mmap_table_tests::advise_all(&from_b) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert!(rt::bytes::eq(from_b.view_of(), b"in-memory-view"));
                let from_v: ReadMap = rt::ReadMap::from_vec(&vec![1, 2, 3, 4]);
                let end_3__ = 'defer_3: {
                    match rt::mmap_table_tests::advise_all(&from_v) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    {
                        let dir: Str = match rt::os::temp_dir("/tmp", "b2_madv") {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        let end_4__ = 'defer_4: {
                            let small_path: Str = rt::path::join(&dir, "small.bin");
                            match rt::os::replace_file(
                                &small_path,
                                b"hello-madvise",
                                Durability::RenameOnly,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let small: ReadMap = match rt::os::mmap_ro(&small_path) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let end_5__ = 'defer_5: {
                                match rt::mmap_table_tests::advise_all(&small) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 Err(e.into()),
                                };
                                assert!(rt::bytes::eq(small.view_of(), b"hello-madvise"));
                                let big_path: Str = rt::path::join(&dir, "big.bin");
                                let mut payload: Bytes = Bytes::with_capacity(20480);
                                for i in 0u64..20480 {
                                    rt::push_byte(&mut payload, (i & 255) as u8);
                                }
                                match rt::os::replace_file(
                                    &big_path,
                                    &payload,
                                    Durability::RenameOnly,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 Err(e.into()),
                                };
                                let big: ReadMap = match rt::os::mmap_ro(&big_path) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 Err(e.into()),
                                };
                                let end_7__ = 'defer_7: {
                                    match rt::mmap_table_tests::advise_all(&big) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_7 Err(e.into()),
                                    };
                                    assert!(
                                        big.len() == 20480
                                            && rt::bytes::eq(big.view_of(), &payload)
                                    );
                                    Ok(())
                                };
                                let _ = rt::ReadMap::close(big);
                                end_7__
                            };
                            let _ = rt::ReadMap::close(small);
                            end_5__
                        };
                        let _ = rt::os::remove_all(&dir);
                        end_4__
                    }
                };
                let _ = rt::ReadMap::close(from_v);
                end_3__
            };
            let _ = rt::ReadMap::close(from_b);
            end_2__
        };
        let _ = rt::ReadMap::close(empty);
        end_1__
    });
}
