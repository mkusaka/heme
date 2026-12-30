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
    UnseededRandom,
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
pub fn error_text(e: Error) -> Str {
    match e {
        Error::Io => Str::lit("i/o error"),
        Error::Truncated => Str::lit("unexpected end of file"),
        Error::Corrupt => Str::lit("corrupt page, cell, or record"),
        Error::InvalidHeader => Str::lit("not a SQLite 3 database"),
        Error::Unsupported => Str::lit("unsupported SQLite feature"),
        Error::Sql(at) => heme_rt::text(&[&"SQL syntax error at byte ", &at]),
        Error::NotFound => Str::lit("not found"),
        Error::Usage => Str::lit("usage error"),
        Error::Ambiguous => Str::lit("ambiguous column name"),
        Error::IntegerOverflow => Str::lit("integer overflow"),
        Error::ResourceLimit => Str::lit("query exceeds resource limit"),
        Error::Full => Str::lit("database or disk is full"),
        Error::Busy => Str::lit("database is locked"),
        Error::Constraint => Str::lit("constraint failed"),
        Error::Mismatch => Str::lit("datatype mismatch"),
        Error::Transaction => Str::lit("invalid transaction state"),
        Error::BrokenPipe => Str::lit("broken pipe"),
        Error::UnseededRandom => Str::lit(
            "random generator is unseeded; call Database.seed_random, Database.set_random_seed, or bsqlite_set_random_seed",
        ),
    }
}
