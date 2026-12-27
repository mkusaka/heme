//! Translated from `std.tests.os_net`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/net_tests.blood
#[test]
#[cfg(test)]
fn wsa_err_to_errno_maps_winsock2_error_codes_to_target_std_os_errno_constants() {
    rt::testing::check(|| {
        assert_eq!(rt::sys::wsa_err_to_errno(10035), libc::EAGAIN);
        assert_eq!(rt::sys::wsa_err_to_errno(10036), libc::EINPROGRESS);
        assert_eq!(rt::sys::wsa_err_to_errno(10061), libc::ECONNREFUSED);
        assert_eq!(rt::sys::wsa_err_to_errno(10054), libc::ECONNRESET);
        assert_eq!(rt::sys::wsa_err_to_errno(10053), libc::ECONNABORTED);
        assert_eq!(rt::sys::wsa_err_to_errno(10060), libc::ETIMEDOUT);
        assert_eq!(rt::sys::wsa_err_to_errno(10048), libc::EADDRINUSE);
        assert_eq!(rt::sys::wsa_err_to_errno(10013), libc::EACCES);
        assert_eq!(rt::sys::wsa_err_to_errno(10004), libc::EINTR);
        assert_eq!(rt::sys::wsa_err_to_errno(10022), libc::EINVAL);
        assert_eq!(rt::sys::wsa_err_to_errno(10014), libc::EINVAL);
        assert_eq!(rt::sys::wsa_err_to_errno(10055), libc::ENOBUFS);
        assert_eq!(rt::sys::wsa_err_to_errno(8), libc::ENOMEM);
        assert_eq!(rt::sys::wsa_err_to_errno(10024), libc::EMFILE);
        assert_eq!(rt::sys::wsa_err_to_errno(10047), libc::EAFNOSUPPORT);
        assert_eq!(rt::sys::wsa_err_to_errno(10043), libc::EPROTONOSUPPORT);
        assert_eq!(rt::sys::wsa_err_to_errno(10042), libc::ENOPROTOOPT);
        assert_eq!(rt::sys::wsa_err_to_errno(10057), libc::ENOTCONN);
        assert_eq!(rt::sys::wsa_err_to_errno(10058), libc::EPIPE);
        assert_eq!(rt::sys::wsa_err_to_errno(10101), libc::EPIPE);
        assert_eq!(rt::sys::wsa_err_to_errno(10009), libc::EBADF);
        assert_eq!(rt::sys::wsa_err_to_errno(10037), libc::EALREADY);
        assert_eq!(rt::sys::wsa_err_to_errno(10038), libc::ENOTSOCK);
        assert_eq!(rt::sys::wsa_err_to_errno(10040), libc::EMSGSIZE);
        assert_eq!(rt::sys::wsa_err_to_errno(10041), libc::EPROTOTYPE);
        assert_eq!(rt::sys::wsa_err_to_errno(10049), libc::EADDRNOTAVAIL);
        assert_eq!(rt::sys::wsa_err_to_errno(10051), libc::ENETUNREACH);
        assert_eq!(rt::sys::wsa_err_to_errno(10056), libc::EISCONN);
        assert_eq!(rt::sys::wsa_err_to_errno(10065), libc::EHOSTUNREACH);
        assert_eq!(rt::sys::wsa_err_to_errno(10092), libc::ENOTSUP);
        assert_eq!(rt::sys::wsa_err_to_errno(99999), libc::EIO);
        // Single source of truth: win32_error_to_errno delegates 10000..=11999 to wsa_err_to_errno.
        // Single source of truth: win32_error_to_errno delegates 10000..=11999 to wsa_err_to_errno.
        assert_eq!(rt::sys::win32_error_to_errno(10055), libc::ENOBUFS);
        assert_eq!(rt::sys::win32_error_to_errno(10042), libc::ENOPROTOOPT);
        assert_eq!(rt::sys::win32_error_to_errno(10047), libc::EAFNOSUPPORT);
        assert_eq!(rt::sys::win32_error_to_errno(10057), libc::ENOTCONN);
        assert_eq!(rt::sys::win32_error_to_errno(10058), libc::EPIPE);
        assert_eq!(rt::sys::win32_error_to_errno(10065), libc::EHOSTUNREACH);
        // Socket errno constants live in ERRNO_ROWS so Errno.name() and Errno.message() know them.
        // Socket errno constants live in ERRNO_ROWS so Errno.name() and Errno.message() know them.
        assert_eq!(
            &*(Errno {
                code: libc::ENOTSOCK
            })
            .name(),
            "ENOTSOCK"
        );
        assert_eq!(
            &*(Errno {
                code: libc::EMSGSIZE
            })
            .name(),
            "EMSGSIZE"
        );
        assert_eq!(
            &*(Errno {
                code: libc::EPROTOTYPE
            })
            .name(),
            "EPROTOTYPE"
        );
        assert_eq!(
            &*(Errno {
                code: libc::ENOPROTOOPT
            })
            .name(),
            "ENOPROTOOPT"
        );
        assert_eq!(
            &*(Errno {
                code: libc::EPROTONOSUPPORT
            })
            .name(),
            "EPROTONOSUPPORT"
        );
        assert_eq!(
            &*(Errno {
                code: libc::EAFNOSUPPORT
            })
            .name(),
            "EAFNOSUPPORT"
        );
        assert_eq!(
            &*(Errno {
                code: libc::EADDRNOTAVAIL
            })
            .name(),
            "EADDRNOTAVAIL"
        );
        assert_eq!(
            &*(Errno {
                code: libc::ENETUNREACH
            })
            .name(),
            "ENETUNREACH"
        );
        assert_eq!(
            &*(Errno {
                code: libc::EISCONN
            })
            .name(),
            "EISCONN"
        );
        assert_eq!(
            &*(Errno {
                code: libc::ENOTCONN
            })
            .name(),
            "ENOTCONN"
        );
        assert_eq!(
            &*(Errno {
                code: libc::EHOSTUNREACH
            })
            .name(),
            "EHOSTUNREACH"
        );
        assert_eq!(
            &*(Errno {
                code: libc::EALREADY
            })
            .name(),
            "EALREADY"
        );
        Ok(())
    });
}
