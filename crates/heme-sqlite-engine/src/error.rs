use crate::*;

/// Every failure the engine raises: one closed set so `?` composes everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Io,
    Truncated,
    Corrupt,
    InvalidHeader,
    Unsupported,
    Sql(u64),
    NotFound,
    Usage,
    Ambiguous,
    IntegerOverflow,
    ResourceLimit,
    Full,
    BrokenPipe,
    Busy,
    Constraint,
    Mismatch,
    Transaction,
}

/// Sub-classification of [[Error.Constraint]] derived from the engine's last extended
/// SQLite constraint code (`pager.err_ext`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstraintKind {
    Check,
    ForeignKey,
    NotNull,
    PrimaryKey,
    Trigger,
    Unique,
    RowId,
    DataType,
}

/// Maps an internal SQLite extended constraint code (`EXT_CONSTRAINT_*`) to its
/// [[ConstraintKind]], returning `None` when `code` is `0` or not a constraint subcode.
pub fn constraint_kind_of_ext(code: i32) -> Option<ConstraintKind> {
    if code == EXT_CONSTRAINT_CHECK {
        return Some(ConstraintKind::Check);
    }
    if code == EXT_CONSTRAINT_FOREIGNKEY {
        return Some(ConstraintKind::ForeignKey);
    }
    if code == EXT_CONSTRAINT_NOTNULL {
        return Some(ConstraintKind::NotNull);
    }
    if code == EXT_CONSTRAINT_PRIMARYKEY {
        return Some(ConstraintKind::PrimaryKey);
    }
    if code == EXT_CONSTRAINT_TRIGGER {
        return Some(ConstraintKind::Trigger);
    }
    if code == EXT_CONSTRAINT_UNIQUE {
        return Some(ConstraintKind::Unique);
    }
    if code == EXT_CONSTRAINT_ROWID {
        return Some(ConstraintKind::RowId);
    }
    if code == EXT_CONSTRAINT_DATATYPE {
        return Some(ConstraintKind::DataType);
    }
    None
}

/// Target POSIX `EDQUOT` errno (`122` on Linux, `69` on macOS/Wasm), or
/// `None` on Windows where disk-quota errors map onto `std.os.ENOSPC`.
pub fn posix_edquot() -> Option<i32> {
    match target_os() {
        Os::Linux => Some(122),
        Os::MacOs | Os::Wasm => Some(69),
        Os::Windows => None,
    }
}

/// True when an OS `errno` reports an out-of-space or disk-quota condition
/// (`ENOSPC`, or POSIX `EDQUOT`; Windows maps `ERROR_DISK_FULL`,
/// `ERROR_HANDLE_DISK_FULL`, `ERROR_DISK_QUOTA_EXCEEDED`, `STATUS_DISK_FULL`,
/// and `STATUS_DISK_QUOTA_EXCEEDED` onto `std.os.ENOSPC`).
pub fn io_code_is_full(code: i32) -> bool {
    code == libc::ENOSPC || posix_edquot() == Some(code)
}

/// The one mapping from a `std.sys.IoError` onto the engine `Error` taxonomy:
/// out-of-space and disk-quota failures surface as `Error.Full`, everything
/// else as `Error.Io`.
pub fn io_to_err(err: &IoError) -> Error {
    match err.kind {
        IoKind::Other(code) => {
            if io_code_is_full(code) {
                Error::Full
            } else {
                Error::Io
            }
        }
        _ => Error::Io,
    }
}

/// The one home for engine failure prose (CLI and tests read this; `Error` derives `std.Show`).
pub fn error_text(e: Error) -> String {
    match e {
        Error::Io => "i/o error".to_string(),
        Error::Truncated => "unexpected end of file".to_string(),
        Error::Corrupt => "corrupt page, cell, or record".to_string(),
        Error::InvalidHeader => "not a SQLite 3 database".to_string(),
        Error::Unsupported => "unsupported SQLite feature".to_string(),
        Error::Sql(at) => format!("SQL syntax error at byte {at}"),
        Error::NotFound => "not found".to_string(),
        Error::Usage => "usage error".to_string(),
        Error::Ambiguous => "ambiguous column name".to_string(),
        Error::IntegerOverflow => "integer overflow".to_string(),
        Error::ResourceLimit => "query exceeds resource limit".to_string(),
        Error::Full => "database or disk is full".to_string(),
        Error::Busy => "database is locked".to_string(),
        Error::Constraint => "constraint failed".to_string(),
        Error::Mismatch => "datatype mismatch".to_string(),
        Error::Transaction => "invalid transaction state".to_string(),
        Error::BrokenPipe => "broken pipe".to_string(),
    }
}
