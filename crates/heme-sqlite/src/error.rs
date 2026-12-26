//! Blood's closed set of failures, and how SQLite's errors map onto it.
use crate::lex::{Token, lex};
use rusqlite::ffi;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    Io,
    Truncated,
    Corrupt,
    InvalidHeader,
    Unsupported,
    /// A syntax error at a byte offset within its statement.
    Sql(usize),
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

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Error::Io => "i/o error",
            Error::Truncated => "unexpected end of file",
            Error::Corrupt => "corrupt page, cell, or record",
            Error::InvalidHeader => "not a SQLite 3 database",
            Error::Unsupported => "unsupported SQLite feature",
            Error::Sql(at) => return write!(f, "SQL syntax error at byte {at}"),
            Error::NotFound => "not found",
            Error::Usage => "usage error",
            Error::Ambiguous => "ambiguous column name",
            Error::IntegerOverflow => "integer overflow",
            Error::ResourceLimit => "query exceeds resource limit",
            Error::Full => "database or disk is full",
            Error::BrokenPipe => "broken pipe",
            Error::Busy => "database is locked",
            Error::Constraint => "constraint failed",
            Error::Mismatch => "datatype mismatch",
            Error::Transaction => "invalid transaction state",
        })
    }
}

/// An I/O failure; a full disk or an exhausted quota is its own case.
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        match e.raw_os_error() {
            Some(libc::ENOSPC | libc::EDQUOT) => Error::Full,
            Some(libc::EPIPE) => Error::BrokenPipe,
            _ => Error::Io,
        }
    }
}

/// `(message prefix or fragment, meaning)` for errors SQLite reports as a generic `SQLITE_ERROR`.
/// The first match wins.
const MESSAGES: &[(&str, Error)] = &[
    ("no such module", Error::Unsupported),
    ("no such collation sequence", Error::Unsupported),
    ("no such savepoint", Error::Transaction),
    ("no such", Error::NotFound),
    ("cannot join using column", Error::NotFound),
    ("has no column named", Error::NotFound),
    ("does not match any PRIMARY KEY or UNIQUE", Error::NotFound),
    ("may not be modified", Error::NotFound),
    ("no tables specified", Error::NotFound),
    ("unknown database", Error::Unsupported),
    (
        "unable to identify the object to be reindexed",
        Error::NotFound,
    ),
    ("ambiguous column name", Error::Ambiguous),
    ("does not match any column", Error::NotFound),
    ("already exists", Error::Constraint),
    ("there is already", Error::Constraint),
    ("cannot be dropped", Error::Unsupported),
    ("into wal mode from within", Error::Transaction),
    ("integer overflow", Error::IntegerOverflow),
    ("cannot start a transaction", Error::Transaction),
    ("no transaction is active", Error::Transaction),
    ("cannot VACUUM", Error::Transaction),
    (
        "do not have the same number of result columns",
        Error::Unsupported,
    ),
    ("sub-select returns", Error::Unsupported),
    ("misuse of aggregate", Error::Unsupported),
    ("misuse of window function", Error::Unsupported),
    ("a GROUP BY clause is required", Error::Unsupported),
    ("HAVING clause on a non-aggregate query", Error::Unsupported),
    (
        "ESCAPE expression must be a single character",
        Error::Unsupported,
    ),
    ("in the requested context", Error::Unsupported),
    ("circular reference", Error::Unsupported),
    (
        "ORDER BY may not be used with non-aggregate",
        Error::Unsupported,
    ),
    ("string or blob too big", Error::ResourceLimit),
    ("too many", Error::Unsupported),
    ("Expression tree is too large", Error::Unsupported),
    ("parser stack overflow", Error::Unsupported),
    ("malformed JSON", Error::Sql(0)),
    ("bad JSON path", Error::Sql(0)),
];

const AGGREGATES: &[&str] = &[
    "avg",
    "count",
    "group_concat",
    "max",
    "min",
    "string_agg",
    "sum",
    "total",
];

/// A statement whose error SQLite positions differently from Blood, or not at all.
struct Statement<'a> {
    sql: &'a str,
    toks: Vec<Token>,
}

impl Statement<'_> {
    fn is(&self, i: usize, s: &str) -> bool {
        self.toks.get(i).is_some_and(|t| t.is(self.sql, s))
    }
    /// Offset of token `i`, or the end of the text.
    fn at(&self, i: usize) -> usize {
        self.toks.get(i).map_or(self.sql.len(), |t| t.at)
    }
    fn find(&self, from: usize, s: &str) -> Option<usize> {
        (from..self.toks.len()).find(|i| self.is(*i, s))
    }
    /// The `n`th token that spells `name`, quoted or not.
    fn named(&self, name: &str, n: usize) -> Option<usize> {
        let same = |t: &Token| t.is_name() && t.unquoted(self.sql).eq_ignore_ascii_case(name);
        (0..self.toks.len()).filter(|i| same(&self.toks[*i])).nth(n)
    }
    /// The commas and the closing parenthesis that end each item of the list opened at `open`.
    fn list(&self, open: usize) -> Vec<usize> {
        let (mut depth, mut out) = (0, vec![]);
        for i in open..self.toks.len() {
            depth += i32::from(self.is(i, "("));
            depth -= i32::from(self.is(i, ")"));
            if depth == 0 || (depth == 1 && self.is(i, ",")) {
                out.push(i);
            }
            if depth == 0 {
                break;
            }
        }
        out
    }
    /// The object a CREATE or DROP statement names.
    fn object(&self) -> usize {
        let skip = [
            "CREATE", "DROP", "UNIQUE", "TABLE", "VIEW", "INDEX", "TRIGGER", "IF", "NOT", "EXISTS",
        ];
        let i = (0..self.toks.len()).find(|i| !skip.iter().any(|w| self.is(*i, w)));
        i.unwrap_or(self.toks.len())
    }

    /// A call that names no function, or one with the wrong number of arguments.
    fn call(&self, msg: &str, reported: Option<usize>) -> Error {
        let from = reported.unwrap_or(0);
        let name = self.toks.iter().position(|t| t.at >= from).unwrap_or(0);
        let Some(open) = self.find(name, "(") else {
            return Error::Unsupported;
        };
        let ends = self.list(open);
        let args = if ends.first() == Some(&(open + 1)) {
            0
        } else {
            ends.len()
        };
        let is = |names: &[&str]| names.iter().any(|n| self.is(name, n));
        let known = msg.contains("wrong number") || msg.contains("likelihood");
        if known && is(AGGREGATES) {
            // Blood stops where it expected the list to close.
            let limit = usize::from(is(&["group_concat", "string_agg"])) + 1;
            return Error::Sql(self.at(ends[args.min(limit).saturating_sub(1)]));
        }
        if !known && (args == 1 || is(&["json_group_array", "json_group_object"])) {
            return Error::Unsupported;
        }
        Error::Sql(self.at(open))
    }

    /// `VALUES` rows of the wrong width: the first extra comma, or the end of a short row.
    fn values(&self) -> Error {
        let Some(v) = self.find(0, "VALUES") else {
            return Error::Usage;
        };
        if !self.is(0, "INSERT") && !self.is(0, "REPLACE") {
            return Error::Sql(self.sql.len());
        }
        let columns = self
            .find(0, "(")
            .filter(|c| *c < v)
            .map(|c| self.list(c).len());
        let mut want = columns;
        let mut open = v + 1;
        while self.is(open, "(") {
            let ends = self.list(open);
            let last = *ends.last().unwrap_or(&open);
            let n = want.unwrap_or(ends.len());
            if ends.len() != n {
                return Error::Sql(self.at(if ends.len() > n { ends[n - 1] } else { last }));
            }
            want = Some(n);
            open = last + 2;
        }
        // Every row agrees, so the table has another width.
        let ends = self.list(v + 1);
        Error::Sql(self.at(ends.first().copied().unwrap_or(v)))
    }

    /// Errors that depend on the statement, tried before the message table.
    fn special(&self, msg: &str, reported: Option<usize>) -> Option<Error> {
        let quoted = |mark: &str| {
            let rest = msg.split_once(mark)?.1;
            Some(
                rest.trim_matches(['"', ' '])
                    .split(['"', ' ', ':'])
                    .next()?
                    .to_string(),
            )
        };
        let at_name = |name: Option<String>, n: usize| {
            Error::Sql(
                name.and_then(|x| self.named(&x, n))
                    .map_or(0, |i| self.at(i)),
            )
        };
        if [
            "no such function",
            "not authorized to use function",
            "wrong number of arguments",
            "argument to likelihood",
        ]
        .iter()
        .any(|m| msg.contains(m))
        {
            return Some(self.call(msg, reported));
        }
        if msg.contains("values were supplied")
            || msg.contains(" values for ")
            || msg.contains("VALUES must")
        {
            return Some(if self.is(0, "WITH") || self.is(0, "SELECT") {
                Error::Unsupported
            } else {
                self.values()
            });
        }
        if msg.contains("term out of range") {
            let by = (0..self.toks.len()).rfind(|i| self.is(*i, "BY"));
            return Some(Error::Sql(self.at(by.map_or(usize::MAX, |i| i + 1))));
        }
        if let Some(q) = msg
            .strip_prefix("no such table: ")
            .and_then(|t| t.split_once('.'))
        {
            return (!q.0.eq_ignore_ascii_case("main")).then_some(Error::Unsupported);
        }
        if msg.contains("duplicate WITH table name") {
            let second = quoted("name: ").and_then(|n| self.named(&n, 1));
            return Some(Error::Sql(self.at(second.map_or(0, |i| i + 1))));
        }
        if self.is(0, "ALTER") {
            let missing = msg.contains("no such");
            return (!missing && !msg.contains("syntax") && !msg.contains("incomplete"))
                .then_some(Error::Sql(0));
        }
        if self.is(0, "DROP")
            && (msg.starts_with("use DROP TABLE") || msg.contains("may not be dropped"))
        {
            return Some(Error::Sql(self.at(self.object())));
        }
        if !self.is(0, "CREATE") {
            return None;
        }
        if msg.contains("already exists") {
            let named = self.is(1, "VIEW") || self.is(1, "TRIGGER");
            return match () {
                () if named => Some(Error::Sql(self.at(self.object()))),
                () if msg.starts_with("view ") => Some(Error::Sql(0)),
                () => None,
            };
        }
        if msg.contains("reserved for internal use") {
            return Some(Error::Sql(self.at(self.object())));
        }
        let after_body = || {
            let ends = self.find(0, "(").map(|o| self.list(o));
            Error::Sql(
                self.at(ends
                    .and_then(|e| e.last().copied())
                    .map_or(usize::MAX, |i| i + 1)),
            )
        };
        let index = self.is(1, "INDEX") || self.is(1, "UNIQUE");
        Some(match () {
            () if index && msg.contains("no such column") => at_name(quoted("column: "), 0),
            () if msg.contains("unknown table option") || msg.contains("PRIMARY KEY missing") => {
                after_body()
            }
            () if msg.contains("duplicate column name") => at_name(quoted("name: "), 1),
            () if msg.contains("more than one primary key") => {
                let first = self.find(0, "PRIMARY").map_or(0, |i| i + 1);
                Error::Sql(self.at(self.find(first, "PRIMARY").unwrap_or(usize::MAX)))
            }
            () if msg.contains("datatype for ") => {
                let column =
                    quoted("datatype for ").and_then(|c| Some(c.split_once('.')?.1.to_string()));
                at_name(column, 0)
            }
            () if msg.contains("has no column named") => {
                let name = quoted("named ").unwrap_or_default();
                let count = (0..)
                    .take_while(|n| self.named(&name, *n).is_some())
                    .count();
                at_name(Some(name), count.saturating_sub(1))
            }
            () if msg.contains("unknown column") => at_name(quoted("unknown column "), 0),
            () => return None,
        })
    }
}

/// Translates an engine error raised by `sql`, a single statement.
pub fn from_sqlite(e: &rusqlite::Error, sql: &str) -> Error {
    let (code, msg, offset) = match e {
        rusqlite::Error::SqliteFailure(f, m) => (f.extended_code, m.as_deref().unwrap_or(""), None),
        rusqlite::Error::SqlInputError {
            error, msg, offset, ..
        } => (
            error.extended_code,
            msg.as_str(),
            usize::try_from(*offset).ok(),
        ),
        _ => return Error::Io,
    };
    match code.get() & 0xff {
        ffi::SQLITE_CONSTRAINT => Error::Constraint,
        ffi::SQLITE_BUSY | ffi::SQLITE_LOCKED | ffi::SQLITE_PROTOCOL => Error::Busy,
        ffi::SQLITE_CORRUPT | ffi::SQLITE_FORMAT => Error::Corrupt,
        ffi::SQLITE_NOTADB => Error::InvalidHeader,
        ffi::SQLITE_FULL => Error::Full,
        ffi::SQLITE_IOERR | ffi::SQLITE_CANTOPEN | ffi::SQLITE_PERM => Error::Io,
        ffi::SQLITE_READONLY => Error::Transaction,
        ffi::SQLITE_MISMATCH => {
            // A LIMIT that is not a number.
            let toks = lex(sql);
            let limit = toks.iter().position(|t| t.is(sql, "LIMIT"));
            match limit.filter(|_| toks[0].is(sql, "SELECT")) {
                Some(i) => Error::Sql(toks.get(i + 1).map_or(sql.len(), |t| t.at)),
                None => Error::Mismatch,
            }
        }
        ffi::SQLITE_TOOBIG | ffi::SQLITE_NOMEM => Error::ResourceLimit,
        ffi::SQLITE_AUTH => Error::Unsupported,
        _ => {
            let st = Statement {
                sql,
                toks: lex(sql),
            };
            let known = || MESSAGES.iter().find(|(m, _)| msg.contains(m)).map(|k| k.1);
            st.special(msg, offset).or_else(known).unwrap_or_else(|| {
                let end = msg.contains("incomplete input").then_some(sql.len());
                Error::Sql(offset.or(end).unwrap_or(0))
            })
        }
    }
}
