//! Translated from `std.tests.os_errno`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/errno_tests.blood
#[test]
#[cfg(test)]
fn errno_rows_derives_every_name_code_and_per_os_text_from_errno_specs() {
    rt::testing::check(|| {
        assert_eq!(
            (*rt::ERRNO_ROWS).len() as u64,
            (*rt::ERRNO_SPECS).len() as u64
        );
        assert_eq!((*rt::ERRNO_SPECS).len() as u64, 51);
        for i in 0..(*rt::ERRNO_ROWS).len() as u64 {
            let want_code: i32 = if cfg!(target_os = "linux") {
                (*rt::ERRNO_SPECS)[i as usize].linux
            } else {
                (*rt::ERRNO_SPECS)[i as usize].macos
            };
            assert_eq!((*rt::ERRNO_ROWS)[i as usize].code, want_code);
            assert_eq!(
                &*(*rt::ERRNO_ROWS)[i as usize].name,
                &*(*rt::ERRNO_SPECS)[i as usize].name
            );
            let text_matches: bool = match &(*rt::ERRNO_SPECS)[i as usize].text {
                ErrnoText::Shared(text) => (*rt::ERRNO_ROWS)[i as usize].text == *text,
                ErrnoText::Linux { linux, other } => {
                    (*rt::ERRNO_ROWS)[i as usize].text
                        == (if cfg!(target_os = "linux") {
                            rt::owned(&linux)
                        } else {
                            rt::owned(&other)
                        })
                }
            };
            assert!(text_matches);
            let e: Errno = Errno {
                code: (*rt::ERRNO_ROWS)[i as usize].code,
            };
            assert_eq!(&*e.name(), &*(*rt::ERRNO_ROWS)[i as usize].name);
            assert_eq!(&*e.message(), &*(*rt::ERRNO_ROWS)[i as usize].text);
            for j in i + 1..(*rt::ERRNO_ROWS).len() as u64 {
                assert!((*rt::ERRNO_SPECS)[j as usize].name != (*rt::ERRNO_SPECS)[i as usize].name);
            }
        }
        Ok(())
    });
}

// std/os/errno_tests.blood
#[test]
#[cfg(test)]
fn errno_lookup_keeps_the_unknown_code_fallback_for_every_target() {
    rt::testing::check(|| {
        let unknown: i32 = 140;
        for i in 0..(*rt::ERRNO_SPECS).len() as u64 {
            assert!((*rt::ERRNO_SPECS)[i as usize].linux != unknown);
            assert!((*rt::ERRNO_SPECS)[i as usize].macos != unknown);
            assert!((*rt::ERRNO_SPECS)[i as usize].windows != unknown);
        }
        let e: Errno = Errno { code: unknown };
        assert_eq!(&*e.name(), "");
        let want: Str = if cfg!(target_os = "linux") {
            Str::lit("Unknown error 140")
        } else {
            Str::lit("Unknown error: 140")
        };
        assert_eq!(&*e.message(), &*want);
        let zero: Errno = Errno { code: 0 };
        assert_eq!(&*zero.name(), "");
        let want_zero: Str = if cfg!(target_os = "linux") {
            Str::lit("Unknown error 0")
        } else {
            Str::lit("Unknown error: 0")
        };
        assert_eq!(&*zero.message(), &*want_zero);
        Ok(())
    });
}

// std/os/errno_tests.blood
#[test]
#[cfg(test)]
fn errno_name_and_errno_message_stay_allocation_free_for_a_known_code() {
    rt::testing::check(|| {
        assert_eq!(rt::errno_test_known_lookup(), 31);
        Ok(())
    });
}
