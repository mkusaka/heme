//! Translated from `std.os.sys_abi_tests`.
pub use crate::made::types::*;
use crate::os::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// Rounds byte offset `off` up to the next multiple of power-of-two alignment `align`.
#[cfg(test)]
pub fn c_align(off: u64, align: u64) -> u64 {
    (off + align - 1) & !(align - 1)
}

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// Appends Winsock2 constants from `std/os/net.blood` (live `std.os.*` on Windows, else
/// `net_consts_for_os(std.os.Os.Windows)` for cross-OS probe generation).
#[cfg(test)]
pub fn push_win_net_rows(s: &mut Str) {
    let wn: NetConsts = rt::os::net_consts_for_os(Os::Windows);
    let af_inet6: i32 = { wn.af_inet6 };
    let sol_socket: i32 = { wn.sol_socket };
    let so_reuseaddr: i32 = { wn.so_reuseaddr };
    let so_broadcast: i32 = { wn.so_broadcast };
    let so_error: i32 = { wn.so_error };
    let so_sndbuf: i32 = { wn.so_sndbuf };
    let so_rcvbuf: i32 = { wn.so_rcvbuf };
    let fionread: u64 = { wn.fionread };
    rt::os::sys_abi_tests::row(s, "AF_UNSPEC", rt::os::AF_UNSPEC as i64);
    rt::os::sys_abi_tests::row(s, "AF_INET", rt::os::AF_INET as i64);
    rt::os::sys_abi_tests::row(s, "AF_INET6", af_inet6 as i64);
    rt::os::sys_abi_tests::row(s, "SOCK_STREAM", rt::os::SOCK_STREAM as i64);
    rt::os::sys_abi_tests::row(s, "SOCK_DGRAM", rt::os::SOCK_DGRAM as i64);
    rt::os::sys_abi_tests::row(s, "SOL_SOCKET", sol_socket as i64);
    rt::os::sys_abi_tests::row(s, "SO_REUSEADDR", so_reuseaddr as i64);
    rt::os::sys_abi_tests::row(s, "SO_BROADCAST", so_broadcast as i64);
    rt::os::sys_abi_tests::row(s, "SO_EXCLUSIVEADDRUSE", rt::os::SO_EXCLUSIVEADDRUSE as i64);
    rt::os::sys_abi_tests::row(s, "SO_ERROR", so_error as i64);
    rt::os::sys_abi_tests::row(s, "SD_SEND", rt::os::SHUT_WR as i64);
    rt::os::sys_abi_tests::row(s, "IPPROTO_TCP", rt::os::IPPROTO_TCP as i64);
    rt::os::sys_abi_tests::row(s, "TCP_NODELAY", rt::os::TCP_NODELAY as i64);
    rt::os::sys_abi_tests::row(s, "SO_SNDBUF", so_sndbuf as i64);
    rt::os::sys_abi_tests::row(s, "SO_RCVBUF", so_rcvbuf as i64);
    rt::os::sys_abi_tests::row_u32(s, "FIONREAD", fionread as u32);
    rt::os::sys_abi_tests::row_u32(s, "FIONBIO", rt::os::FIONBIO as u32);
}

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// Appends canonical `std.rt` Win32 structs (`WinFileTime`, `WinSystemInfo`), virtual-memory and
/// thread constants (`rt_win32.blood`), and `priv` file-mapping flags (`win_fd_table.blood`).
#[cfg(test)]
pub fn push_win_rt_rows(s: &mut Str) {
    let s16: u64 = std::mem::size_of::<u16>() as u64;
    let s32: u64 = std::mem::size_of::<u32>() as u64;
    let s64: u64 = std::mem::size_of::<u64>() as u64;
    let a64: u64 = std::mem::align_of::<u64>() as u64;
    // FILETIME (std.rt.WinFileTime: lo: u32, hi: u32)
    // FILETIME (std.rt.WinFileTime: lo: u32, hi: u32)
    rt::os::sys_abi_tests::row_size(s, "FILETIME", std::mem::size_of::<WinFileTime>() as u64);
    rt::os::sys_abi_tests::row_align(s, "FILETIME", std::mem::align_of::<WinFileTime>() as u64);
    rt::os::sys_abi_tests::row_off(s, "FILETIME", "dwLowDateTime", 0);
    rt::os::sys_abi_tests::row_off(s, "FILETIME", "dwHighDateTime", s32);
    // SYSTEM_INFO (std.rt.WinSystemInfo)
    // SYSTEM_INFO (std.rt.WinSystemInfo)
    rt::os::sys_abi_tests::row_size(
        s,
        "SYSTEM_INFO",
        std::mem::size_of::<WinSystemInfo>() as u64,
    );
    rt::os::sys_abi_tests::row_align(
        s,
        "SYSTEM_INFO",
        std::mem::align_of::<WinSystemInfo>() as u64,
    );
    let si_page: u64 = s32;
    let si_min: u64 = rt::os::sys_abi_tests::c_align(si_page + s32, a64);
    let si_max: u64 = si_min + s64;
    let si_mask: u64 = si_max + s64;
    let si_ncpu: u64 = si_mask + s64;
    let si_ptype: u64 = si_ncpu + s32;
    let si_gran: u64 = si_ptype + s32;
    let si_lvl: u64 = si_gran + s32;
    let si_rev: u64 = si_lvl + s16;
    rt::os::sys_abi_tests::row_off(s, "SYSTEM_INFO", "dwOemId", 0);
    rt::os::sys_abi_tests::row_off(s, "SYSTEM_INFO", "dwPageSize", si_page);
    rt::os::sys_abi_tests::row_off(s, "SYSTEM_INFO", "lpMinimumApplicationAddress", si_min);
    rt::os::sys_abi_tests::row_off(s, "SYSTEM_INFO", "lpMaximumApplicationAddress", si_max);
    rt::os::sys_abi_tests::row_off(s, "SYSTEM_INFO", "dwActiveProcessorMask", si_mask);
    rt::os::sys_abi_tests::row_off(s, "SYSTEM_INFO", "dwNumberOfProcessors", si_ncpu);
    rt::os::sys_abi_tests::row_off(s, "SYSTEM_INFO", "dwProcessorType", si_ptype);
    rt::os::sys_abi_tests::row_off(s, "SYSTEM_INFO", "dwAllocationGranularity", si_gran);
    rt::os::sys_abi_tests::row_off(s, "SYSTEM_INFO", "wProcessorLevel", si_lvl);
    rt::os::sys_abi_tests::row_off(s, "SYSTEM_INFO", "wProcessorRevision", si_rev);
    rt::os::sys_abi_tests::row_u32(s, "MEM_COMMIT", rt::rt::WIN_MEM_COMMIT);
    rt::os::sys_abi_tests::row_u32(s, "MEM_RESERVE", rt::rt::WIN_MEM_RESERVE);
    rt::os::sys_abi_tests::row_u32(s, "MEM_DECOMMIT", rt::rt::WIN_MEM_DECOMMIT);
    rt::os::sys_abi_tests::row_u32(s, "MEM_RELEASE", rt::rt::WIN_MEM_RELEASE);
    rt::os::sys_abi_tests::row_u32(s, "MEM_RESET", rt::rt::WIN_MEM_RESET);
    rt::os::sys_abi_tests::row_u32(s, "PAGE_NOACCESS", rt::rt::WIN_PAGE_NOACCESS);
    rt::os::sys_abi_tests::row_u32(s, "PAGE_READWRITE", rt::rt::WIN_PAGE_READWRITE);
    rt::os::sys_abi_tests::row_u32(
        s,
        "STACK_SIZE_PARAM_IS_A_RESERVATION",
        rt::rt::WIN_STACK_SIZE_PARAM_IS_A_RESERVATION,
    );
    rt::os::sys_abi_tests::row_u32(
        s,
        "ALL_PROCESSOR_GROUPS",
        rt::rt::WIN_ALL_PROCESSOR_GROUPS as u32,
    );
    rt::os::sys_abi_tests::row_u32(
        s,
        "PROCESSOR_ARCHITECTURE_AMD64",
        rt::rt::WIN_PROCESSOR_ARCH_AMD64 as u32,
    );
    rt::os::sys_abi_tests::row_u32(
        s,
        "PROCESSOR_ARCHITECTURE_ARM64",
        rt::rt::WIN_PROCESSOR_ARCH_ARM64 as u32,
    );
    rt::os::sys_abi_tests::row_u32(s, "PAGE_READONLY", rt::rt::WFD_PAGE_READONLY);
    rt::os::sys_abi_tests::row_u32(s, "FILE_MAP_READ", rt::rt::WFD_FILE_MAP_READ);
}

// std/os/sys_abi_tests.blood
#[cfg(test)]
/// Appends CryptoAPI (`pal_win_tls_roots.blood`) and WSAPoll (`pal_win_poll.blood`) `priv`
/// constants and `CERT_CONTEXT` / `CERT_ENHKEY_USAGE` layout checks.
#[cfg(test)]
pub fn push_win_tls_poll_rows(s: &mut Str) {
    let a64: u64 = std::mem::align_of::<u64>() as u64;
    rt::os::sys_abi_tests::row(s, "WSAEINTR", rt::sys::WIN_WSAEINTR as i64);
    rt::os::sys_abi_tests::row_size(s, "CERT_CONTEXT", rt::sys::WIN_CERT_CTX_SIZE);
    rt::os::sys_abi_tests::row_align(s, "CERT_CONTEXT", a64);
    rt::os::sys_abi_tests::row_off(
        s,
        "CERT_CONTEXT",
        "dwCertEncodingType",
        rt::sys::WIN_CERT_CTX_OFF_ENCODING,
    );
    rt::os::sys_abi_tests::row_off(
        s,
        "CERT_CONTEXT",
        "pbCertEncoded",
        rt::sys::WIN_CERT_CTX_OFF_PB_ENCODED,
    );
    rt::os::sys_abi_tests::row_off(
        s,
        "CERT_CONTEXT",
        "cbCertEncoded",
        rt::sys::WIN_CERT_CTX_OFF_CB_ENCODED,
    );
    rt::os::sys_abi_tests::row_size(s, "CERT_ENHKEY_USAGE", rt::sys::WIN_EKU_HDR_SIZE);
    rt::os::sys_abi_tests::row_align(s, "CERT_ENHKEY_USAGE", a64);
    rt::os::sys_abi_tests::row_off(
        s,
        "CERT_ENHKEY_USAGE",
        "cUsageIdentifier",
        rt::sys::WIN_EKU_OFF_COUNT,
    );
    rt::os::sys_abi_tests::row_off(
        s,
        "CERT_ENHKEY_USAGE",
        "rgpszUsageIdentifier",
        rt::sys::WIN_EKU_OFF_OIDS_PTR,
    );
    rt::os::sys_abi_tests::row_u32(
        s,
        "LOAD_LIBRARY_SEARCH_SYSTEM32",
        rt::rt::WIN_LOAD_LIBRARY_SEARCH_SYSTEM32,
    );
    rt::os::sys_abi_tests::row_u32(s, "X509_ASN_ENCODING", rt::sys::WIN_X509_ASN_ENCODING);
    rt::os::sys_abi_tests::row_u32(
        s,
        "CERT_ARCHIVED_PROP_ID",
        rt::sys::WIN_CERT_ARCHIVED_PROP_ID,
    );
    rt::os::sys_abi_tests::row_u32(
        s,
        "CERT_DISALLOWED_FILETIME_PROP_ID",
        rt::sys::WIN_CERT_DISALLOWED_FILETIME_PROP_ID,
    );
    rt::os::sys_abi_tests::row_u32(
        s,
        "CERT_DISALLOWED_ENHKEY_USAGE_PROP_ID",
        rt::sys::WIN_CERT_DISALLOWED_ENHKEY_USAGE_PROP_ID,
    );
    rt::os::sys_abi_tests::row_u32(
        s,
        "CERT_NOT_BEFORE_FILETIME_PROP_ID",
        rt::sys::WIN_CERT_NOT_BEFORE_FILETIME_PROP_ID,
    );
    rt::os::sys_abi_tests::row_u32(
        s,
        "CERT_ROOT_PROGRAM_NAME_CONSTRAINTS_PROP_ID",
        rt::sys::WIN_CERT_ROOT_PROGRAM_NAME_CONSTRAINTS_PROP_ID,
    );
    rt::os::sys_abi_tests::row_u32(
        s,
        "CERT_NOT_BEFORE_ENHKEY_USAGE_PROP_ID",
        rt::sys::WIN_CERT_NOT_BEFORE_ENHKEY_USAGE_PROP_ID,
    );
    // Older Windows SDK headers do not define 128 yet; where one does, it must match.
    // Older Windows SDK headers do not define 128 yet; where one does, it must match.
    s.push_str("#ifdef CERT_DISALLOWED_CA_FILETIME_PROP_ID\n");
    rt::os::sys_abi_tests::row_u32(
        s,
        "CERT_DISALLOWED_CA_FILETIME_PROP_ID",
        rt::sys::WIN_CERT_DISALLOWED_CA_FILETIME_PROP_ID,
    );
    s.push_str("#endif\n");
    rt::os::sys_abi_tests::row_u32(
        s,
        "CERT_FIND_PROP_ONLY_ENHKEY_USAGE_FLAG",
        rt::sys::WIN_CERT_FIND_PROP_ONLY_ENHKEY_USAGE_FLAG,
    );
    rt::os::sys_abi_tests::row_u32(s, "CRYPT_E_NOT_FOUND", rt::sys::WIN_CRYPT_E_NOT_FOUND);
    rt::os::sys_abi_tests::row_u32(s, "ERROR_NO_MORE_ITEMS", rt::sys::WIN_ERROR_NO_MORE_ITEMS);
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
