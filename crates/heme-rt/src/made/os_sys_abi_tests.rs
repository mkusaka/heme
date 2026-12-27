//! Translated from `std.os.sys_abi_tests`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// Appends the scatter-gather ABI rows: `struct iovec` size/offsets against [[NetIov2]] on both
/// POSIX targets, and Linux `struct msghdr` size/offsets against [[NetMsgHdr2]].
#[cfg(test)]
pub fn push_sendmsg_rows(s: &mut Str) {
    s.push_str(&rt::text(&[
        &"_Static_assert(sizeof(struct iovec) == ",
        &(std::mem::size_of::<u64>() as u64 * 2),
        &"ULL, \"sizeof iovec\");\n",
    ]));
    s.push_str(&rt::text(&[
        &"_Static_assert(sizeof(struct iovec) * 2 == ",
        &(std::mem::size_of::<NetIov2>() as u64),
        &"ULL, \"sizeof iovec pair\");\n",
    ]));
    s.push_str("_Static_assert(offsetof(struct iovec, iov_base) == 0ULL, \"iovec.iov_base\");\n");
    s.push_str(&rt::text(&[
        &"_Static_assert(offsetof(struct iovec, iov_len) == ",
        &(std::mem::size_of::<u64>() as u64),
        &"ULL, \"iovec.iov_len\");\n",
    ]));
    if cfg!(target_os = "linux") {
        s.push_str(&rt::text(&[
            &"_Static_assert(sizeof(struct msghdr) == ",
            &(std::mem::size_of::<NetMsgHdr2>() as u64),
            &"ULL, \"sizeof linux msghdr\");\n",
        ]));
        s.push_str(
            "_Static_assert(offsetof(struct msghdr, msg_name) == 0ULL, \"msghdr.msg_name\");\n",
        );
        s.push_str("_Static_assert(offsetof(struct msghdr, msg_namelen) == 8ULL, \"msghdr.msg_namelen\");\n");
        s.push_str(
            "_Static_assert(offsetof(struct msghdr, msg_iov) == 16ULL, \"msghdr.msg_iov\");\n",
        );
        s.push_str("_Static_assert(offsetof(struct msghdr, msg_iovlen) == 24ULL, \"msghdr.msg_iovlen\");\n");
        s.push_str("_Static_assert(offsetof(struct msghdr, msg_control) == 32ULL, \"msghdr.msg_control\");\n");
        s.push_str("_Static_assert(offsetof(struct msghdr, msg_controllen) == 40ULL, \"msghdr.msg_controllen\");\n");
        s.push_str(
            "_Static_assert(offsetof(struct msghdr, msg_flags) == 48ULL, \"msghdr.msg_flags\");\n",
        );
        s.push_str("_Static_assert(sizeof(struct cmsghdr) == 16ULL, \"sizeof linux cmsghdr\");\n");
        s.push_str(
            "_Static_assert(offsetof(struct cmsghdr, cmsg_len) == 0ULL, \"cmsghdr.cmsg_len\");\n",
        );
        s.push_str("_Static_assert(offsetof(struct cmsghdr, cmsg_level) == 8ULL, \"cmsghdr.cmsg_level\");\n");
        s.push_str("_Static_assert(offsetof(struct cmsghdr, cmsg_type) == 12ULL, \"cmsghdr.cmsg_type\");\n");
        s.push_str("_Static_assert(CMSG_LEN(1) == 17ULL, \"CMSG_LEN(1)\");\n");
        s.push_str("_Static_assert(CMSG_SPACE(1) == 24ULL, \"CMSG_SPACE(1)\");\n");
        s.push_str("_Static_assert(MSG_CTRUNC == 8, \"MSG_CTRUNC\");\n");
    }
}

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// Appends the POSIX Unix-domain socket rows: `AF_UNIX`, the `sockaddr_un` layout against
/// [[UnixAddress]], and Linux `SO_PEERCRED`/`struct ucred` field offsets.
#[cfg(test)]
pub fn push_unix_socket_rows(s: &mut Str) {
    rt::os::sys_abi_tests::row(s, "AF_UNIX", rt::os::AF_UNIX as i64);
    s.push_str(&rt::text(&[
        &"_Static_assert(sizeof(struct sockaddr_un) <= ",
        &(std::mem::size_of::<UnixAddress>() as u64),
        &", \"sockaddr_un fits UnixAddress\");\n",
    ]));
    s.push_str("_Static_assert(offsetof(struct sockaddr_un, sun_path) == 2ULL, \"sockaddr_un.sun_path\");\n");
    s.push_str(&rt::text(&[
        &"_Static_assert(sizeof(((struct sockaddr_un *)0)->sun_path) - 1 == ",
        &rt::os::UNIX_PATH_MAX,
        &"ULL, \"UNIX_PATH_MAX\");\n",
    ]));
    if cfg!(target_os = "linux") {
        rt::os::sys_abi_tests::row(s, "O_PATH", rt::os::UNIX_LINUX_O_PATH as i64);
        rt::os::sys_abi_tests::row(s, "SO_PEERCRED", rt::os::UNIX_SO_PEERCRED as i64);
        s.push_str(&rt::text(&[
            &"_Static_assert(sizeof(struct ucred) == ",
            &rt::os::UNIX_UCRED_LEN,
            &"ULL, \"sizeof ucred\");\n",
        ]));
        s.push_str("_Static_assert(offsetof(struct ucred, pid) == 0ULL, \"ucred.pid\");\n");
        s.push_str("_Static_assert(offsetof(struct ucred, uid) == 4ULL, \"ucred.uid\");\n");
        s.push_str("_Static_assert(offsetof(struct ucred, gid) == 8ULL, \"ucred.gid\");\n");
        s.push_str("_Static_assert(offsetof(struct sockaddr_un, sun_family) == 0ULL, \"sockaddr_un.sun_family\");\n");
    } else {
        rt::os::sys_abi_tests::row(s, "O_SEARCH", rt::os::UNIX_DARWIN_O_SEARCH as i64);
        s.push_str("_Static_assert(offsetof(struct sockaddr_un, sun_len) == 0ULL, \"sockaddr_un.sun_len\");\n");
        s.push_str("_Static_assert(offsetof(struct sockaddr_un, sun_family) == 1ULL, \"sockaddr_un.sun_family\");\n");
    }
}

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// One row: the C header's signed symbol `name` must equal Blood's `v`.
#[cfg(test)]
pub fn row(s: &mut Str, name: &str, v: i64) {
    s.push_str(&rt::text(&[
        &"_Static_assert((long long)(",
        &name,
        &") == (long long)(",
        &v,
        &"), \"drift: ",
        &name,
        &"\");\n",
    ]));
}

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// One row: `_Alignof(ty)` must equal Blood's `al`.
#[cfg(test)]
pub fn row_align(s: &mut Str, ty: &str, al: u64) {
    s.push_str(&rt::text(&[
        &"_Static_assert(_Alignof(",
        &ty,
        &") == ",
        &al,
        &"ULL, \"drift: alignof ",
        &ty,
        &"\");\n",
    ]));
}

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// One row: `offsetof(ty, field)` must equal Blood's `off`.
#[cfg(test)]
pub fn row_off(s: &mut Str, ty: &str, field: &str, off: u64) {
    s.push_str(&rt::text(&[
        &"_Static_assert(offsetof(",
        &ty,
        &", ",
        &field,
        &") == ",
        &off,
        &"ULL, \"drift: ",
        &ty,
        &".",
        &field,
        &"\");\n",
    ]));
}

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// One row: `sizeof(ty)` must equal Blood's `sz`.
#[cfg(test)]
pub fn row_size(s: &mut Str, ty: &str, sz: u64) {
    s.push_str(&rt::text(&[
        &"_Static_assert(sizeof(",
        &ty,
        &") == ",
        &sz,
        &"ULL, \"drift: sizeof ",
        &ty,
        &"\");\n",
    ]));
}

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// One row: the C header's unsigned 32-bit symbol `name` must equal Blood's `v`.
#[cfg(test)]
pub fn row_u32(s: &mut Str, name: &str, v: u32) {
    s.push_str(&rt::text(&[
        &"_Static_assert((unsigned int)(",
        &name,
        &") == ",
        &v,
        &"U, \"drift: ",
        &name,
        &"\");\n",
    ]));
}

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// One row: the C header's unsigned 64-bit symbol `name` must equal Blood's `v`.
#[cfg(test)]
pub fn row_u64(s: &mut Str, name: &str, v: u64) {
    s.push_str(&rt::text(&[
        &"_Static_assert((unsigned long long)(",
        &name,
        &") == ",
        &v,
        &"ULL, \"drift: ",
        &name,
        &"\");\n",
    ]));
}
