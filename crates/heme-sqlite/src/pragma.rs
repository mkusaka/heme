//! The PRAGMAs Blood knows. Engine settings are answered from here with Blood's values; anything
//! stored in the database goes to SQLite.
use crate::error::Error;
use crate::lex::{Kind, lex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    /// Read only here; changes are `Op::JournalMode`.
    JournalMode,
    Synchronous,
    WalAutocheckpoint,
    CacheSize,
    BusyTimeout,
    LockingMode,
    Fullfsync,
    TempStore,
    MmapSize,
    Threads,
    TrustedSchema,
    FastPaths,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Op {
    Get(Setting),
    Set(Setting, i64),
    /// Run by SQLite as written.
    Native,
    /// `journal_mode = wal|delete`; `true` for WAL.
    JournalMode(bool),
    /// Run by SQLite, and needs a writable database.
    Write,
}

/// Words SQLite's grammar does not accept as a PRAGMA value.
const RESERVED: &[&str] = &[
    "ADD",
    "ALL",
    "ALTER",
    "AND",
    "AS",
    "AUTOINCREMENT",
    "BETWEEN",
    "CASE",
    "CHECK",
    "COLLATE",
    "COMMIT",
    "CONSTRAINT",
    "CREATE",
    "DEFERRABLE",
    "DISTINCT",
    "DROP",
    "ELSE",
    "ESCAPE",
    "EXCEPT",
    "EXISTS",
    "FOREIGN",
    "FROM",
    "GROUP",
    "HAVING",
    "IN",
    "INDEX",
    "INSERT",
    "INTERSECT",
    "INTO",
    "IS",
    "ISNULL",
    "JOIN",
    "LIMIT",
    "NOT",
    "NOTHING",
    "NOTNULL",
    "NULL",
    "OR",
    "ORDER",
    "PRIMARY",
    "REFERENCES",
    "RETURNING",
    "SELECT",
    "SET",
    "TABLE",
    "THEN",
    "TO",
    "TRANSACTION",
    "UNION",
    "UNIQUE",
    "UPDATE",
    "USING",
    "VALUES",
    "WHEN",
    "WHERE",
];

fn setting(name: &str) -> Option<Setting> {
    Some(match name {
        "synchronous" => Setting::Synchronous,
        "wal_autocheckpoint" => Setting::WalAutocheckpoint,
        "cache_size" => Setting::CacheSize,
        "busy_timeout" => Setting::BusyTimeout,
        "locking_mode" => Setting::LockingMode,
        "fullfsync" => Setting::Fullfsync,
        "temp_store" => Setting::TempStore,
        "mmap_size" => Setting::MmapSize,
        "threads" => Setting::Threads,
        "trusted_schema" => Setting::TrustedSchema,
        "bsqlite_fast_paths" => Setting::FastPaths,
        _ => return None,
    })
}

/// Leading digits (or `0x` hex digits) as a 31-bit number; anything beyond that range is 0.
fn atoi(text: &str) -> i64 {
    let hex = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"));
    let (t, radix) = hex.map_or((text, 10), |h| (h, 16));
    let n = t.chars().take_while(|c| c.is_digit(radix)).count();
    match i64::from_str_radix(&t[..n], radix) {
        Ok(v) if v <= i64::from(i32::MAX) => v,
        _ => 0,
    }
}

fn boolean(text: &str) -> bool {
    ["on", "true", "yes"]
        .iter()
        .any(|w| text.eq_ignore_ascii_case(w))
        || atoi(text) != 0
}

/// A whole number; a non-number is a syntax error at `at`, an out-of-range one is 0.
fn number(text: &str, negative: bool, at: usize) -> Result<i64, Error> {
    let hex = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"));
    let (t, radix) = hex.map_or((text, 10), |h| (h, 16));
    if t.is_empty() || !t.chars().all(|c| c.is_digit(radix)) {
        return Err(Error::Sql(at));
    }
    let v = i64::from_str_radix(t, radix).unwrap_or(i64::MAX);
    let v = if negative { -v } else { v };
    let hex_negative = hex.is_some() && negative;
    let fits = i32::try_from(v).is_ok() && !hex_negative;
    Ok(if fits { v } else { 0 })
}

/// Parses `PRAGMA [main.]name [= value | (value)]`.
pub fn parse(sql: &str) -> Result<Op, Error> {
    let toks = lex(sql);
    let end = sql.len();
    let at = |i: usize| toks.get(i).map_or(end, |t| t.at);
    let is = |i: usize, s: &str| toks.get(i).is_some_and(|t| t.is(sql, s));
    let name_at = |i: usize| match toks.get(i) {
        Some(t) if t.is_name() => Ok(t.unquoted(sql).to_ascii_lowercase()),
        _ => Err(Error::Sql(at(i))),
    };
    let mut i = 1;
    let mut name = name_at(i)?;
    i += 1;
    if is(i, ".") {
        if name != "main" {
            return Err(Error::Unsupported);
        }
        name = name_at(i + 1)?;
        i += 2;
    }
    let known = setting(&name);
    let paren = is(i, "(");
    if !paren && !is(i, "=") {
        if i < toks.len() {
            return Err(Error::Sql(at(i)));
        }
        if let Some(s) = known {
            return Ok(Op::Get(s));
        }
        return match name.as_str() {
            "wal_checkpoint" => Ok(Op::Write),
            "journal_mode" => Ok(Op::Get(Setting::JournalMode)),
            "page_size" | "page_count" | "freelist_count" | "schema_version" | "user_version"
            | "application_id" | "encoding" | "recursive_triggers" | "foreign_keys"
            | "defer_foreign_keys" | "foreign_key_check" | "foreign_key_list" | "table_info"
            | "table_xinfo" | "index_list" | "index_info" | "index_xinfo" | "database_list"
            | "integrity_check" => Ok(Op::Native),
            _ => Err(Error::Unsupported),
        };
    }
    i += 1;
    let negative = is(i, "-");
    let signed = negative || is(i, "+");
    i += usize::from(signed);
    let Some(tok) = toks.get(i) else {
        return Err(Error::Sql(end));
    };
    let text = tok.unquoted(sql);
    let is_number = tok.kind == Kind::Number;
    let is_text = tok.is_name() || tok.kind == Kind::String;
    let reserved = tok.kind == Kind::Word && RESERVED.iter().any(|w| tok.is(sql, w));
    if (!is_number && (signed || !is_text)) || (is_number && text.contains('_')) || reserved {
        return Err(Error::Sql(tok.at));
    }
    i += 1;
    if paren {
        if !is(i, ")") {
            return Err(Error::Sql(at(i)));
        }
        i += 1;
    }
    if i < toks.len() {
        return Err(Error::Sql(at(i)));
    }
    let on = || i64::from(!negative && boolean(&text));
    let num = || number(&text, negative, tok.at);
    let word = |w: &str| text.eq_ignore_ascii_case(w);
    if let Some(s) = known {
        let v = match s {
            Setting::Fullfsync | Setting::TrustedSchema | Setting::FastPaths => on(),
            Setting::Synchronous => {
                let level = ["off", "normal", "full", "extra"]
                    .iter()
                    .position(|w| word(w));
                let digit = (text.len() == 1).then(|| text.parse().ok()).flatten();
                match level.or(digit).filter(|n| *n <= 3 && !negative) {
                    Some(n) => n as i64,
                    None => return Err(Error::Unsupported),
                }
            }
            Setting::LockingMode => match () {
                () if word("exclusive") => 1,
                () if word("normal") => 0,
                () => return Ok(Op::Get(s)),
            },
            Setting::MmapSize => {
                num()?;
                return Ok(Op::Get(s));
            }
            Setting::Threads => return Ok(Op::Get(s)),
            Setting::TempStore => {
                if !negative && (text == "2" || word("memory")) {
                    return Err(Error::Unsupported);
                }
                i64::from(!negative && (text == "1" || word("file")))
            }
            Setting::BusyTimeout | Setting::WalAutocheckpoint => num()?.max(0),
            Setting::CacheSize => num()?,
            Setting::JournalMode => unreachable!("not a known setting name"),
        };
        return Ok(Op::Set(s, v));
    }
    match name.as_str() {
        "foreign_keys" | "defer_foreign_keys" | "recursive_triggers" => Ok(Op::Native),
        "foreign_key_check" | "foreign_key_list" | "table_info" | "table_xinfo" | "index_list"
        | "index_info" | "index_xinfo"
            if !signed =>
        {
            Ok(Op::Native)
        }
        "journal_mode" if word("wal") || word("delete") => Ok(Op::JournalMode(word("wal"))),
        "wal_checkpoint"
            if ["truncate", "passive", "full", "restart"]
                .iter()
                .any(|w| word(w)) =>
        {
            Ok(Op::Write)
        }
        "user_version" | "application_id" => num().map(|_| Op::Write),
        "page_size" => match num()? {
            n if (512..=65536).contains(&n) && n.count_ones() == 1 => Ok(Op::Write),
            _ => Err(Error::Unsupported),
        },
        _ => Err(Error::Unsupported),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_and_native_pragmas() {
        for (s, want) in [
            ("PRAGMA cache_size", Ok(Op::Get(Setting::CacheSize))),
            ("PRAGMA cache_size=-5", Ok(Op::Set(Setting::CacheSize, -5))),
            (
                "pragma MAIN.cache_size(0x10)",
                Ok(Op::Set(Setting::CacheSize, 16)),
            ),
            (
                "PRAGMA cache_size=99999999999",
                Ok(Op::Set(Setting::CacheSize, 0)),
            ),
            (
                "PRAGMA synchronous=EXTRA",
                Ok(Op::Set(Setting::Synchronous, 3)),
            ),
            ("PRAGMA synchronous=7", Err(Error::Unsupported)),
            ("PRAGMA temp_store=memory", Err(Error::Unsupported)),
            ("PRAGMA fullfsync='on'", Ok(Op::Set(Setting::Fullfsync, 1))),
            (
                "PRAGMA locking_mode=what",
                Ok(Op::Get(Setting::LockingMode)),
            ),
            ("PRAGMA journal_mode=WAL", Ok(Op::JournalMode(true))),
            ("PRAGMA journal_mode=off", Err(Error::Unsupported)),
            ("PRAGMA user_version=5", Ok(Op::Write)),
            ("PRAGMA user_version=x", Err(Error::Sql(20))),
            ("PRAGMA page_size=3", Err(Error::Unsupported)),
            ("PRAGMA table_info(t)", Ok(Op::Native)),
            ("PRAGMA foo", Err(Error::Unsupported)),
            ("PRAGMA", Err(Error::Sql(6))),
            ("PRAGMA temp.user_version", Err(Error::Unsupported)),
            ("PRAGMA user_version = 1 2", Err(Error::Sql(24))),
            ("PRAGMA table_info(select)", Err(Error::Sql(18))),
            ("PRAGMA table_info(t", Err(Error::Sql(19))),
        ] {
            assert_eq!(parse(s), want, "{s}");
        }
    }
}
