//! Runs a script on SQLite with Blood's connection rules.
use crate::error::{Error, from_sqlite};
use crate::lex::{lex, next, statements};
use crate::output::Output;
use crate::pragma::{Op, Setting};
use crate::{admit, math, plan, pragma};
use rusqlite::config::DbConfig;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, ffi};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub const MEMORY: &str = ":memory:";

fn first_word(sql: &str, words: &[&str]) -> bool {
    next(sql, 0).is_some_and(|t| words.iter().any(|w| t.is(sql, w)))
}
fn is_read(sql: &str) -> bool {
    first_word(sql, &["SELECT", "WITH", "VALUES"])
}

/// Whether the script writes, judged only up to its first unparseable statement: that one fails in
/// order later. A journal mode change counts only if `wal`, the current mode, differs.
fn writes(sql: &str, wal: bool) -> bool {
    for s in statements(sql) {
        let Ok(s) = s else { return false };
        if is_read(s) {
            continue;
        }
        if first_word(s, &["PRAGMA"]) {
            match pragma::parse(s) {
                Ok(Op::Write) => return true,
                Ok(Op::JournalMode(m)) if m != wal => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        } else if first_word(s, &["BEGIN"]) {
            let mode = lex(s);
            if mode
                .get(1)
                .is_some_and(|t| t.is(s, "IMMEDIATE") || t.is(s, "EXCLUSIVE"))
            {
                return true;
            }
        } else if !first_word(s, &["COMMIT", "END", "ROLLBACK", "SAVEPOINT", "RELEASE"]) {
            return true;
        }
    }
    false
}

/// What the first bytes of an existing database say.
struct Header {
    wal: bool,
}

/// `None` for a missing or empty file, which reads as an empty database.
fn header(path: &str) -> Result<Option<Header>, Error> {
    let f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let mut b = vec![];
    f.take(100).read_to_end(&mut b)?;
    match b.len() {
        0 => Ok(None),
        100 if b.starts_with(b"SQLite format 3\0") => Ok(Some(Header { wal: b[18] == 2 })),
        100 => Err(Error::InvalidHeader),
        _ => Err(Error::Truncated),
    }
}

/// The path as SQLite should see it. This build treats `file:` as a URI, Blood as a file name.
fn literal(path: &str) -> PathBuf {
    if path.starts_with("file:") {
        Path::new(".").join(path)
    } else {
        path.into()
    }
}

/// A URI that reads a database without creating or requiring its `-shm` file.
fn immutable_uri(path: &str) -> std::io::Result<String> {
    let abs = std::path::absolute(path)?;
    let mut uri = String::from("file://");
    for b in abs.as_os_str().as_bytes() {
        match b {
            b'/' | b'.' | b'-' | b'_' => uri.push(*b as char),
            b if b.is_ascii_alphanumeric() => uri.push(*b as char),
            b => uri += &format!("%{b:02x}"),
        }
    }
    Ok(uri + "?immutable=1")
}

/// Blood's default page cache as a `cache_size` value, in negative KiB.
fn cache_budget(writable: bool) -> i64 {
    if writable { -16384 } else { -8192 }
}

struct Session {
    db: Connection,
    writable: bool,
    memory: bool,
    /// Opened as an immutable file, which hides from SQLite that it is in WAL mode.
    hidden_wal: bool,
    synchronous: Option<i64>,
    cache_size: Option<i64>,
    wal_autocheckpoint: i64,
    busy_timeout: i64,
    exclusive: i64,
    fullfsync: i64,
    temp_store: i64,
    trusted_schema: i64,
    fast_paths: i64,
}

fn open(path: &str, sql: &str) -> Result<Session, Error> {
    let io = |e: rusqlite::Error| from_sqlite(&e, "");
    let mut flags = OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_URI;
    let memory = path == MEMORY;
    let mut writable = true;
    let mut hidden_wal = false;
    let mut db = if memory {
        Connection::open_in_memory()
    } else {
        if path.is_empty() || Path::new(path).is_dir() {
            return Err(Error::Io);
        }
        let head = header(path)?;
        writable = writes(sql, head.as_ref().is_some_and(|h| h.wal));
        if writable {
            flags |= OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE;
            Connection::open_with_flags(literal(path), flags)
        } else if let Some(h) = head {
            let holds_data =
                |suffix| std::fs::metadata(format!("{path}{suffix}")).is_ok_and(|m| m.len() > 0);
            // SQLite can only roll back an interrupted transaction on a writable connection.
            flags |= if holds_data("-journal") {
                OpenFlags::SQLITE_OPEN_READ_WRITE
            } else {
                OpenFlags::SQLITE_OPEN_READ_ONLY
            };
            if h.wal && !holds_data("-wal") {
                hidden_wal = true;
                // An ordinary read-only connection would leave -wal and -shm files behind.
                Connection::open_with_flags(immutable_uri(path)?, flags)
            } else {
                Connection::open_with_flags(literal(path), flags)
            }
        } else {
            // Reading never creates the file. An empty name is a private on-disk database, which
            // reports journal_mode=delete as the missing file would.
            Connection::open_with_flags("", flags | OpenFlags::SQLITE_OPEN_READ_WRITE)
        }
    }
    .map_err(io)?;
    // Double-quoted text is always a name, and foreign keys start disabled.
    for (c, on) in [
        (DbConfig::SQLITE_DBCONFIG_DQS_DML, false),
        (DbConfig::SQLITE_DBCONFIG_DQS_DDL, false),
        (DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY, false),
    ] {
        db.set_db_config(c, on).map_err(io)?;
    }
    db.busy_timeout(std::time::Duration::ZERO).map_err(io)?;
    math::register(&db).map_err(io)?;
    db.pragma_update(None, "cache_size", cache_budget(writable || memory))
        .map_err(io)?;
    db.authorizer(Some(|c: AuthContext<'_>| match c.action {
        AuthAction::Function { function_name } if !admit::supports_function(function_name) => {
            Authorization::Deny
        }
        _ => Authorization::Allow,
    }))
    .map_err(io)?;
    Ok(Session {
        db,
        writable,
        memory,
        hidden_wal,
        synchronous: None,
        cache_size: None,
        wal_autocheckpoint: 1000,
        busy_timeout: 0,
        exclusive: 0,
        fullfsync: 0,
        temp_store: 0,
        trusted_schema: 1,
        fast_paths: 1,
    })
}

/// Appends a REAL the way SQLite converts one to text, 17 significant digits.
fn push_real(out: &mut Vec<u8>, x: f64) {
    let mut b = [0u8; 64];
    // SAFETY: the format takes one double, and SQLite writes at most `b.len()` bytes including the
    // terminating NUL.
    unsafe {
        ffi::sqlite3_snprintf(b.len() as i32, b.as_mut_ptr().cast(), c"%!.17g".as_ptr(), x);
    }
    out.extend(b.iter().take_while(|c| **c != 0));
}

impl Session {
    /// Runs one statement and appends its rows. Column names precede a nonempty result.
    fn query(&self, sql: &str, header: bool, out: &mut Output) -> Result<(), Error> {
        let fail = |e: rusqlite::Error| from_sqlite(&e, sql);
        let mut st = self.db.prepare(sql).map_err(fail)?;
        if st.parameter_count() > 0 {
            return Err(Error::Usage);
        }
        let n = st.column_count();
        let mut names = vec![];
        if header && n > 0 {
            let all: Vec<&str> = st.column_names().collect();
            names = (all.join("\t") + "\n").into_bytes();
        }
        let mut rows = st.raw_query();
        while let Some(r) = rows.next().map_err(fail)? {
            let b = out.buf();
            b.append(&mut names);
            for i in 0..n {
                if i > 0 {
                    b.push(b'\t');
                }
                match r.get_ref(i).map_err(fail)? {
                    ValueRef::Null => {}
                    ValueRef::Integer(v) => write!(b, "{v}")?,
                    ValueRef::Real(v) => push_real(b, v),
                    // As in the `sqlite3` shell, text ends at its first NUL.
                    ValueRef::Text(v) => b.extend(v.iter().take_while(|c| **c != 0)),
                    ValueRef::Blob(v) => b.extend_from_slice(v),
                }
            }
            b.push(b'\n');
            out.flush_full()?;
        }
        Ok(())
    }

    fn journal_mode(&self) -> String {
        if self.hidden_wal {
            return "wal".into();
        }
        self.db
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap_or_default()
    }

    /// Answers an engine setting with the value Blood's engine would have.
    fn setting(&self, s: Setting) -> (&'static str, String) {
        let (name, v) = match s {
            Setting::JournalMode => return ("journal_mode", self.journal_mode()),
            Setting::Synchronous => {
                // On Apple systems an existing WAL database opens with NORMAL.
                let relaxed = cfg!(target_os = "macos") && self.journal_mode() == "wal";
                let default = if relaxed { 1 } else { 2 };
                ("synchronous", self.synchronous.unwrap_or(default))
            }
            Setting::CacheSize => {
                let budget = cache_budget(self.writable || self.memory);
                ("cache_size", self.cache_size.unwrap_or(budget))
            }
            Setting::LockingMode => {
                let m = if self.exclusive == 1 {
                    "exclusive"
                } else {
                    "normal"
                };
                return ("locking_mode", m.into());
            }
            Setting::WalAutocheckpoint => ("wal_autocheckpoint", self.wal_autocheckpoint),
            Setting::BusyTimeout => ("timeout", self.busy_timeout),
            Setting::Fullfsync => ("fullfsync", self.fullfsync),
            Setting::TempStore => ("temp_store", self.temp_store),
            Setting::MmapSize => ("mmap_size", 0),
            Setting::Threads => ("threads", 0),
            Setting::TrustedSchema => ("trusted_schema", self.trusted_schema),
            Setting::FastPaths => ("bsqlite_fast_paths", self.fast_paths),
        };
        (name, v.to_string())
    }

    fn pragma(&mut self, sql: &str, header: bool, out: &mut Output) -> Result<(), Error> {
        let get = match pragma::parse(sql)? {
            Op::Get(s) => s,
            Op::Set(s, v) => {
                let slot = match s {
                    Setting::Synchronous => self.synchronous.insert(v),
                    Setting::CacheSize => self.cache_size.insert(v),
                    Setting::WalAutocheckpoint => &mut self.wal_autocheckpoint,
                    Setting::BusyTimeout => &mut self.busy_timeout,
                    Setting::LockingMode => &mut self.exclusive,
                    Setting::Fullfsync => &mut self.fullfsync,
                    Setting::TempStore => &mut self.temp_store,
                    Setting::TrustedSchema => &mut self.trusted_schema,
                    Setting::FastPaths => &mut self.fast_paths,
                    Setting::JournalMode | Setting::MmapSize | Setting::Threads => {
                        unreachable!("never set")
                    }
                };
                *slot = v;
                if s != Setting::FastPaths {
                    self.query(sql, false, &mut Output::default())?;
                }
                let echoes = matches!(
                    s,
                    Setting::WalAutocheckpoint
                        | Setting::BusyTimeout
                        | Setting::LockingMode
                        | Setting::FastPaths
                );
                if !echoes {
                    return Ok(());
                }
                s
            }
            // A script that changed the mode would have opened the database for writing.
            Op::JournalMode(_) if self.hidden_wal => Setting::JournalMode,
            Op::Native | Op::Write | Op::JournalMode(_) => return self.query(sql, header, out),
        };
        let (name, v) = self.setting(get);
        if header {
            writeln!(out.buf(), "{name}")?;
        }
        Ok(writeln!(out.buf(), "{v}")?)
    }

    fn statement(&mut self, sql: &str, header: bool, out: &mut Output) -> Result<(), Error> {
        if first_word(sql, &["PRAGMA"]) {
            return self.pragma(sql, header, out);
        }
        admit::check(sql)?;
        self.query(sql, header, out)
    }
}

/// Runs `sql` against `path` and prints its rows once everything succeeded. Each autocommit
/// statement is durable on its own; an open transaction ends with the script. Returns the plan of
/// the last statement when `want_plan` is set and the script held one.
pub fn run(
    path: &str,
    sql: &str,
    header: bool,
    want_plan: bool,
) -> Result<Option<&'static str>, Error> {
    // A script without statements never opens, creates or locks the database.
    if statements(sql).next().is_none() {
        return Ok(None);
    }
    let mut s = open(path, sql)?;
    let mut out = Output::default();
    let mut last = "";
    for stmt in statements(sql) {
        last = stmt?;
        s.statement(last, header, &mut out)?;
    }
    let plan = want_plan.then(|| {
        if is_read(last) {
            plan::describe(&s.db, last)
        } else {
            plan::CONSTANT
        }
    });
    drop(s);
    out.publish()?;
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_writing_scripts_open_for_writing() {
        for (s, w) in [
            ("SELECT 1; BEGIN; SAVEPOINT a; RELEASE a; COMMIT", false),
            ("PRAGMA cache_size=1; PRAGMA journal_mode", false),
            ("PRAGMA journal_mode=delete", false),
            ("PRAGMA journal_mode=wal", true),
            ("PRAGMA user_version=1", true),
            ("BEGIN IMMEDIATE", true),
            ("SELECT 1; INSERT INTO t VALUES(1)", true),
            ("SELECT 'x; INSERT INTO t VALUES(1)", false),
            ("PRAGMA nope; DELETE FROM t", false),
        ] {
            assert_eq!(writes(s, false), w, "{s}");
        }
    }

    #[test]
    fn reals_match_sqlite_text() {
        let f = |x| {
            let mut v = vec![];
            push_real(&mut v, x);
            String::from_utf8(v).unwrap()
        };
        assert_eq!(f(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(f(1.0), "1.0");
        assert_eq!(f(1e100), "1.0e+100");
        assert_eq!(f(f64::NEG_INFINITY), "-Inf");
    }

    #[test]
    fn uris_escape_everything_special() {
        let u = immutable_uri("/a b/%?#é").unwrap();
        assert_eq!(u, "file:///a%20b/%25%3f%23%c3%a9?immutable=1");
    }
}
