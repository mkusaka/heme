//! Errors carrying an exit status.
use std::io;

#[derive(Debug, Clone)]
pub struct SedError {
    pub msg: String,
    /// 2 for usage and syntax errors, 4 for I/O failures and undefined labels.
    pub code: u8,
}

pub type Res<T> = Result<T, SedError>;

impl SedError {
    pub fn usage(msg: impl Into<String>) -> Self {
        Self {
            msg: msg.into(),
            code: 2,
        }
    }
    pub fn fatal(msg: impl Into<String>) -> Self {
        Self {
            msg: msg.into(),
            code: 4,
        }
    }
}

/// The message for the errno alone, as Blood words it.
pub fn os_message(e: &io::Error) -> String {
    let code = e.raw_os_error().unwrap_or(match e.kind() {
        // std rejects a NUL in a path before the system call.
        io::ErrorKind::InvalidInput => libc::EINVAL,
        _ => libc::EIO,
    });
    let code = if code == libc::EPERM {
        libc::EACCES
    } else {
        code
    };
    let text = io::Error::from_raw_os_error(code).to_string();
    match text.rfind(" (os error ") {
        Some(p) => text[..p].to_string(),
        None => text,
    }
}
