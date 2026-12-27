//! What Blood calls the errors of the system (`std/os/errno_gen.blood`).

/// Why a call failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Errno {
    pub code: i32,
}

/// Name, code and text on Linux, then code and text on macOS.
type Row = (&'static str, i32, &'static str, i32, &'static str);
#[rustfmt::skip]
const ROWS: [Row; 51] = [
    ("EPERM", 1, "Operation not permitted", 1, "Operation not permitted"),
    ("ENOENT", 2, "No such file or directory", 2, "No such file or directory"),
    ("ESRCH", 3, "No such process", 3, "No such process"),
    ("EINTR", 4, "Interrupted system call", 4, "Interrupted system call"),
    ("EIO", 5, "Input/output error", 5, "Input/output error"),
    ("EBADF", 9, "Bad file descriptor", 9, "Bad file descriptor"),
    ("ECHILD", 10, "No child processes", 10, "No child processes"),
    ("EAGAIN", 11, "Resource temporarily unavailable", 35, "Resource temporarily unavailable"),
    ("ENOMEM", 12, "Cannot allocate memory", 12, "Cannot allocate memory"),
    ("EACCES", 13, "Permission denied", 13, "Permission denied"),
    ("EBUSY", 16, "Device or resource busy", 16, "Resource busy"),
    ("EEXIST", 17, "File exists", 17, "File exists"),
    ("EXDEV", 18, "Invalid cross-device link", 18, "Cross-device link"),
    ("ENOTDIR", 20, "Not a directory", 20, "Not a directory"),
    ("EISDIR", 21, "Is a directory", 21, "Is a directory"),
    ("EINVAL", 22, "Invalid argument", 22, "Invalid argument"),
    ("ENFILE", 23, "Too many open files in system", 23, "Too many open files in system"),
    ("EMFILE", 24, "Too many open files", 24, "Too many open files"),
    ("ENOSPC", 28, "No space left on device", 28, "No space left on device"),
    ("ESPIPE", 29, "Illegal seek", 29, "Illegal seek"),
    ("EPIPE", 32, "Broken pipe", 32, "Broken pipe"),
    ("ENOTSUP", 95, "Operation not supported", 45, "Operation not supported"),
    ("EADDRINUSE", 98, "Address already in use", 48, "Address already in use"),
    ("ECONNABORTED", 103, "Software caused connection abort", 53, "Software caused connection abort"),
    ("ECONNRESET", 104, "Connection reset by peer", 54, "Connection reset by peer"),
    ("ENOBUFS", 105, "No buffer space available", 55, "No buffer space available"),
    ("EPROTO", 71, "Protocol error", 100, "Protocol error"),
    ("ETIMEDOUT", 110, "Connection timed out", 60, "Operation timed out"),
    ("ECONNREFUSED", 111, "Connection refused", 61, "Connection refused"),
    ("EINPROGRESS", 115, "Operation now in progress", 36, "Operation now in progress"),
    ("ELOOP", 40, "Too many levels of symbolic links", 62, "Too many levels of symbolic links"),
    ("ENAMETOOLONG", 36, "File name too long", 63, "File name too long"),
    ("ENOTEMPTY", 39, "Directory not empty", 66, "Directory not empty"),
    ("ENOSYS", 38, "Function not implemented", 78, "Function not implemented"),
    ("ENOTSOCK", 88, "Socket operation on non-socket", 38, "Socket operation on non-socket"),
    ("EMSGSIZE", 90, "Message too long", 40, "Message too long"),
    ("EPROTOTYPE", 91, "Protocol wrong type for socket", 41, "Protocol wrong type for socket"),
    ("ENOPROTOOPT", 92, "Protocol not available", 42, "Protocol not available"),
    ("EPROTONOSUPPORT", 93, "Protocol not supported", 43, "Protocol not supported"),
    ("EAFNOSUPPORT", 97, "Address family not supported by protocol", 47, "Address family not supported by protocol family"),
    ("EADDRNOTAVAIL", 99, "Cannot assign requested address", 49, "Can't assign requested address"),
    ("ENETUNREACH", 101, "Network is unreachable", 51, "Network is unreachable"),
    ("EISCONN", 106, "Transport endpoint is already connected", 56, "Socket is already connected"),
    ("ENOTCONN", 107, "Transport endpoint is not connected", 57, "Socket is not connected"),
    ("EHOSTUNREACH", 113, "No route to host", 65, "No route to host"),
    ("EALREADY", 114, "Operation already in progress", 37, "Operation already in progress"),
    ("EFBIG", 27, "File too large", 27, "File too large"),
    ("EROFS", 30, "Read-only file system", 30, "Read-only file system"),
    ("ERANGE", 34, "Numerical result out of range", 34, "Result too large"),
    ("ENOTTY", 25, "Inappropriate ioctl for device", 25, "Inappropriate ioctl for device"),
    ("ECANCELED", 125, "Operation canceled", 89, "Operation canceled"),
];

fn row(code: i32) -> Option<&'static Row> {
    let linux = cfg!(target_os = "linux");
    ROWS.iter().find(|r| code == if linux { r.1 } else { r.3 })
}

impl Errno {
    /// The C name of the code, or an empty text for one that std does not know.
    pub fn name(self) -> &'static str {
        row(self.code).map_or("", |r| r.0)
    }
    /// The text of the code.
    pub fn message(self) -> crate::Str {
        match row(self.code) {
            Some(r) if cfg!(target_os = "linux") => crate::Str::lit(r.2),
            Some(r) => crate::Str::lit(r.4),
            None if cfg!(target_os = "linux") => {
                crate::Str::from(format!("Unknown error {}", self.code))
            }
            None => crate::Str::from(format!("Unknown error: {}", self.code)),
        }
    }
}
