use crate::*;

#[derive(Clone, Debug)]
pub enum PragmaOp {
    JournalMode,
    SetJournalMode(MainMode),
    Synchronous,
    SetSynchronous(SyncPolicy),
    WalAutocheckpoint,
    SetWalAutocheckpoint(u64),
    WalCheckpoint(Checkpoint),
    PageSize,
    SetPageSize(u64),
    PageCount,
    FreelistCount,
    SchemaVersion,
    UserVersion,
    SetUserVersion(u32),
    ApplicationId,
    SetApplicationId(u32),
    Encoding,
    ForeignKeys,
    SetForeignKeys(bool),
    DeferForeignKeys,
    SetDeferForeignKeys(bool),
    RecursiveTriggers,
    SetRecursiveTriggers(bool),
    ForeignKeyCheck,
    ForeignKeyCheckTable(String),
    ForeignKeyList(Option<String>),
    CacheSize,
    SetCacheSize(i64),
    TableInfo(Option<String>),
    TableXInfo(Option<String>),
    IndexList(Option<String>),
    IndexInfo(Option<String>),
    IndexXInfo(Option<String>),
    DatabaseList,
    BusyTimeout,
    SetBusyTimeout(i64),
    IntegrityCheck,
    LockingMode,
    SetLockingMode(bool),
    Fullfsync,
    SetFullfsync(bool),
    TempStore,
    SetTempStore(u8),
    MmapSize,
    Threads,
    TrustedSchema,
    SetTrustedSchema(bool),
    BsqliteFastPaths,
    SetBsqliteFastPaths(bool),
}

impl PragmaOp {
    pub fn writes(&self) -> bool {
        matches!(
            self,
            PragmaOp::SetJournalMode(_)
                | PragmaOp::WalCheckpoint(_)
                | PragmaOp::SetUserVersion(_)
                | PragmaOp::SetApplicationId(_)
                | PragmaOp::SetPageSize(_)
        )
    }
}

#[inline]
pub fn parse_pragma(sql: &[u8]) -> Result<PragmaOp, Error> {
    parse_pragma_inner(sql)
}

pub fn parse_pragma_inner(sql: &[u8]) -> Result<PragmaOp, Error> {
    let tokens = tokenize(sql)?;
    let mut p = Parser {
        b: sql,
        toks: tokens,
        params: &[],
        pos: 0,
        depth: 0,
        parameter_uses: 0,
        syntax: SyntaxUse::Direct,
        slots: None,
        seen_with: false,
    };
    p.expect("PRAGMA")?;
    let mut name = p.ident()?;
    if p.punct(b'.') {
        p.pos += 1;
        if !name_eq(&name, "main") {
            return Err(Error::Unsupported);
        }
        name = p.ident()?;
    }
    let paren = p.punct(b'(');
    if !paren && !p.punct(b'=') {
        end_statement(&p)?;
        if name_eq(&name, "journal_mode") {
            return Ok(PragmaOp::JournalMode);
        }
        if name_eq(&name, "synchronous") {
            return Ok(PragmaOp::Synchronous);
        }
        if name_eq(&name, "wal_autocheckpoint") {
            return Ok(PragmaOp::WalAutocheckpoint);
        }
        if name_eq(&name, "wal_checkpoint") {
            return Ok(PragmaOp::WalCheckpoint(Checkpoint::Passive));
        }
        if name_eq(&name, "page_size") {
            return Ok(PragmaOp::PageSize);
        }
        if name_eq(&name, "page_count") {
            return Ok(PragmaOp::PageCount);
        }
        if name_eq(&name, "freelist_count") {
            return Ok(PragmaOp::FreelistCount);
        }
        if name_eq(&name, "schema_version") {
            return Ok(PragmaOp::SchemaVersion);
        }
        if name_eq(&name, "user_version") {
            return Ok(PragmaOp::UserVersion);
        }
        if name_eq(&name, "application_id") {
            return Ok(PragmaOp::ApplicationId);
        }
        if name_eq(&name, "encoding") {
            return Ok(PragmaOp::Encoding);
        }
        if name_eq(&name, "recursive_triggers") {
            return Ok(PragmaOp::RecursiveTriggers);
        }
        if name_eq(&name, "foreign_keys") {
            return Ok(PragmaOp::ForeignKeys);
        }
        if name_eq(&name, "defer_foreign_keys") {
            return Ok(PragmaOp::DeferForeignKeys);
        }
        if name_eq(&name, "foreign_key_check") {
            return Ok(PragmaOp::ForeignKeyCheck);
        }
        if name_eq(&name, "foreign_key_list") {
            return Ok(PragmaOp::ForeignKeyList(None));
        }
        if name_eq(&name, "cache_size") {
            return Ok(PragmaOp::CacheSize);
        }
        if name_eq(&name, "table_info") {
            return Ok(PragmaOp::TableInfo(None));
        }
        if name_eq(&name, "table_xinfo") {
            return Ok(PragmaOp::TableXInfo(None));
        }
        if name_eq(&name, "index_list") {
            return Ok(PragmaOp::IndexList(None));
        }
        if name_eq(&name, "index_info") {
            return Ok(PragmaOp::IndexInfo(None));
        }
        if name_eq(&name, "index_xinfo") {
            return Ok(PragmaOp::IndexXInfo(None));
        }
        if name_eq(&name, "database_list") {
            return Ok(PragmaOp::DatabaseList);
        }
        if name_eq(&name, "busy_timeout") {
            return Ok(PragmaOp::BusyTimeout);
        }
        if name_eq(&name, "integrity_check") {
            return Ok(PragmaOp::IntegrityCheck);
        }
        if name_eq(&name, "locking_mode") {
            return Ok(PragmaOp::LockingMode);
        }
        if name_eq(&name, "fullfsync") {
            return Ok(PragmaOp::Fullfsync);
        }
        if name_eq(&name, "temp_store") {
            return Ok(PragmaOp::TempStore);
        }
        if name_eq(&name, "mmap_size") {
            return Ok(PragmaOp::MmapSize);
        }
        if name_eq(&name, "threads") {
            return Ok(PragmaOp::Threads);
        }
        if name_eq(&name, "trusted_schema") {
            return Ok(PragmaOp::TrustedSchema);
        }
        if name_eq(&name, "bsqlite_fast_paths") {
            return Ok(PragmaOp::BsqliteFastPaths);
        }
        return Err(Error::Unsupported);
    }
    p.pos += 1;
    let negative = p.punct(b'-');
    let signed = negative || p.punct(b'+');
    if signed {
        p.pos += 1;
    }
    let tok = p.take();
    if tok.kind != TK_NUM && (signed || (!is_ident_token(tok) && tok.kind != TK_STR)) {
        return Err(Error::Sql(tok.off));
    }
    if tok.kind == TK_NUM && find_byte(sql, tok.off, tok_after(tok), b'_') < tok_after(tok) {
        return Err(Error::Sql(tok.off));
    }
    if tok.kind == TK_IDENT && is_reserved_pragma_word(sql, tok) {
        return Err(Error::Sql(tok.off));
    }
    let text = span_text(p.b, tok);
    if paren {
        p.expect_punct(b')')?;
    }
    end_statement(&p)?;
    if name_eq(&name, "foreign_keys")
        || name_eq(&name, "defer_foreign_keys")
        || name_eq(&name, "recursive_triggers")
        || name_eq(&name, "fullfsync")
        || name_eq(&name, "trusted_schema")
        || name_eq(&name, "bsqlite_fast_paths")
    {
        let on = !negative && pragma_bool(&text);
        if name_eq(&name, "bsqlite_fast_paths") {
            return Ok(PragmaOp::SetBsqliteFastPaths(on));
        }
        if name_eq(&name, "fullfsync") {
            return Ok(PragmaOp::SetFullfsync(on));
        }
        if name_eq(&name, "trusted_schema") {
            return Ok(PragmaOp::SetTrustedSchema(on));
        }
        if name_eq(&name, "foreign_keys") {
            return Ok(PragmaOp::SetForeignKeys(on));
        }
        if name_eq(&name, "recursive_triggers") {
            return Ok(PragmaOp::SetRecursiveTriggers(on));
        }
        return Ok(PragmaOp::SetDeferForeignKeys(on));
    }
    if !signed && name_eq(&name, "foreign_key_check") {
        return Ok(PragmaOp::ForeignKeyCheckTable(text.into()));
    }
    if !signed && name_eq(&name, "foreign_key_list") {
        return Ok(PragmaOp::ForeignKeyList(Some(text.into())));
    }
    if !signed && name_eq(&name, "table_info") {
        return Ok(PragmaOp::TableInfo(Some(text.into())));
    }
    if !signed && name_eq(&name, "table_xinfo") {
        return Ok(PragmaOp::TableXInfo(Some(text.into())));
    }
    if !signed && name_eq(&name, "index_list") {
        return Ok(PragmaOp::IndexList(Some(text.into())));
    }
    if !signed && name_eq(&name, "index_info") {
        return Ok(PragmaOp::IndexInfo(Some(text.into())));
    }
    if !signed && name_eq(&name, "index_xinfo") {
        return Ok(PragmaOp::IndexXInfo(Some(text.into())));
    }
    if name_eq(&name, "journal_mode") {
        if name_eq(&text, "wal") {
            return Ok(PragmaOp::SetJournalMode(MainMode::Wal));
        }
        if name_eq(&text, "delete") {
            return Ok(PragmaOp::SetJournalMode(MainMode::Rollback));
        }
    } else if name_eq(&name, "synchronous") && !negative {
        if name_eq(&text, "extra") || text == "3" {
            return Ok(PragmaOp::SetSynchronous(SyncPolicy::Extra));
        }
        if name_eq(&text, "full") || text == "2" {
            return Ok(PragmaOp::SetSynchronous(SyncPolicy::Full));
        }
        if name_eq(&text, "normal") || text == "1" {
            return Ok(PragmaOp::SetSynchronous(SyncPolicy::Normal));
        }
        // In WAL mode OFF skips the commit drain like NORMAL (checkpoints still
        // drain); in DELETE mode NORMAL keeps 3 syncs and OFF skips all syncs.
        if name_eq(&text, "off") || text == "0" {
            return Ok(PragmaOp::SetSynchronous(SyncPolicy::Off));
        }
    } else if name_eq(&name, "locking_mode") {
        // SQLite answers the current mode for any other word.
        if name_eq(&text, "exclusive") {
            return Ok(PragmaOp::SetLockingMode(true));
        }
        if name_eq(&text, "normal") {
            return Ok(PragmaOp::SetLockingMode(false));
        }
        return Ok(PragmaOp::LockingMode);
    } else if name_eq(&name, "mmap_size") {
        // Pages are read through the buffer pool, never a mapping: like SQLite
        // built with SQLITE_MAX_MMAP_SIZE=0, any request answers the effective 0.
        let _ = pragma_number(&text, negative, tok.off)?;
        return Ok(PragmaOp::MmapSize);
    } else if name_eq(&name, "threads") {
        // Single-threaded execution: like SQLite built with
        // SQLITE_MAX_WORKER_THREADS=0, any valid pragma argument leaves the
        // worker-thread limit at 0 and returns it without failing.
        return Ok(PragmaOp::Threads);
    } else if name_eq(&name, "temp_store") {
        // sqlite3 getTempStore: 0..2 by number or name; anything else is DEFAULT.
        // Large sorts spill to an unlinked file, so MEMORY would be a lie.
        if !negative && (text == "1" || name_eq(&text, "file")) {
            return Ok(PragmaOp::SetTempStore(1));
        }
        if !negative && (text == "2" || name_eq(&text, "memory")) {
            return Err(Error::Unsupported);
        }
        return Ok(PragmaOp::SetTempStore(0));
    } else if name_eq(&name, "wal_checkpoint") {
        if name_eq(&text, "truncate") {
            return Ok(PragmaOp::WalCheckpoint(Checkpoint::Truncate));
        }
        if name_eq(&text, "passive") {
            return Ok(PragmaOp::WalCheckpoint(Checkpoint::Passive));
        }
        if name_eq(&text, "full") {
            return Ok(PragmaOp::WalCheckpoint(Checkpoint::Full));
        }
        if name_eq(&text, "restart") {
            return Ok(PragmaOp::WalCheckpoint(Checkpoint::Restart));
        }
    } else if name_eq(&name, "cache_size") {
        return Ok(PragmaOp::SetCacheSize(pragma_number(
            &text, negative, tok.off,
        )?));
    } else if name_eq(&name, "busy_timeout") {
        let n = pragma_number(&text, negative, tok.off)?;
        return Ok(PragmaOp::SetBusyTimeout(if n < 0 { 0 } else { n }));
    } else if name_eq(&name, "wal_autocheckpoint")
        || name_eq(&name, "user_version")
        || name_eq(&name, "application_id")
        || name_eq(&name, "page_size")
    {
        let n = pragma_number(&text, negative, tok.off)?;
        if name_eq(&name, "page_size") {
            if !page_size_valid(n as u64) {
                return Err(Error::Unsupported);
            }
            return Ok(PragmaOp::SetPageSize(n as u64));
        }
        if name_eq(&name, "wal_autocheckpoint") {
            return Ok(PragmaOp::SetWalAutocheckpoint(if n < 0 {
                0
            } else {
                n as u64
            }));
        }
        let word = (n as u64 & 0xffff_ffff) as u32;
        if name_eq(&name, "user_version") {
            return Ok(PragmaOp::SetUserVersion(word));
        }
        return Ok(PragmaOp::SetApplicationId(word));
    }
    Err(Error::Unsupported)
}

// Unquoted SQLite 3.55.0 keywords excluded from the PRAGMA `nmnum` grammar.
pub const PRAGMA_RESERVED: [&str; 55] = [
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

pub fn is_reserved_pragma_word(sql: &[u8], tok: Token) -> bool {
    for kw in PRAGMA_RESERVED.iter() {
        if tok_is(sql, tok, kw) {
            return true;
        }
    }
    false
}

pub fn pragma_bool(text: &str) -> bool {
    if name_eq(text, "on") || name_eq(text, "true") || name_eq(text, "yes") {
        return true;
    }
    if text.len() > 2
        && text.as_bytes()[0] == b'0'
        && text.as_bytes()[1].to_ascii_uppercase() == b'X'
    {
        let mut i: u64 = 2;
        while i < text.len() as u64 && text.as_bytes()[i as usize] == b'0' {
            i += 1;
        }
        let mut v: u64 = 0;
        while i < text.len() as u64 {
            let b = text.as_bytes()[i as usize];
            let d: u64 = if b >= b'0' && b <= b'9' {
                (b - b'0') as u64
            } else if b >= b'a' && b <= b'f' {
                (b - b'a' + 10) as u64
            } else if b >= b'A' && b <= b'F' {
                (b - b'A' + 10) as u64
            } else {
                break;
            };
            v = (v << 4) | d;
            if v > 0x7fff_ffff {
                return false;
            }
            i += 1;
        }
        return v != 0;
    }
    let mut i: u64 = 0;
    while i < text.len() as u64 && text.as_bytes()[i as usize] == b'0' {
        i += 1;
    }
    let mut v: u64 = 0;
    while i < text.len() as u64 {
        let b = text.as_bytes()[i as usize];
        if b < b'0' || b > b'9' {
            break;
        }
        v = v * 10 + (b - b'0') as u64;
        if v > 2_147_483_647 {
            return false;
        }
        i += 1;
    }
    v != 0
}

// sqlite3Atoi accepts an unsigned hex spelling (notably for application_id).
// An integer outside the signed 32-bit range yields zero, not a wrapped word.
pub fn pragma_number(text: &str, negative: bool, at: u64) -> Result<i64, Error> {
    if text.len() > 2
        && text.as_bytes()[0] == b'0'
        && text.as_bytes()[1].to_ascii_uppercase() == b'X'
    {
        let word = match parse_u64_radix(&text[2..text.len()], 16) {
            Ok(v) => v,
            Err(ParseError::Overflow) => return Ok(0),
            Err(_) => return Err(Error::Sql(at)),
        };
        if negative || word > 0x7fff_ffff {
            return Ok(0);
        }
        return Ok(word as i64);
    }
    let arg = if negative {
        format!("-{text}")
    } else {
        text.to_string()
    };
    let n = match parse_i64(&arg) {
        Ok(v) => v,
        Err(ParseError::Overflow) => return Ok(0),
        Err(_) => return Err(Error::Sql(at)),
    };
    if n < -2_147_483_648 || n > 2_147_483_647 {
        Ok(0)
    } else {
        Ok(n)
    }
}

pub fn settings(mode: MainMode) -> Settings {
    // Apple's SQLite opens an existing WAL with synchronous=1. Keep
    // the stronger stable flush until NORMAL is requested explicitly.
    if cfg!(target_os = "macos") && mode == MainMode::Wal {
        return Settings {
            sync: SyncPolicy::AppleWal,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        };
    }
    Settings {
        sync: SyncPolicy::Default,
        threshold: 1000,
        fullfsync: false,
        exclusive: false,
        temp_store: 0,
    }
}

/// Metadata is available before step, including on a read-only connection.
pub fn pragma_labels(op: &PragmaOp) -> Vec<String> {
    match op {
        PragmaOp::JournalMode | PragmaOp::SetJournalMode(_) => vec!["journal_mode".to_string()],
        PragmaOp::Synchronous => vec!["synchronous".to_string()],
        PragmaOp::WalAutocheckpoint | PragmaOp::SetWalAutocheckpoint(_) => {
            vec!["wal_autocheckpoint".to_string()]
        }
        PragmaOp::WalCheckpoint(_) => vec![
            "busy".to_string(),
            "log".to_string(),
            "checkpointed".to_string(),
        ],
        PragmaOp::PageSize => vec!["page_size".to_string()],
        PragmaOp::PageCount => vec!["page_count".to_string()],
        PragmaOp::FreelistCount => vec!["freelist_count".to_string()],
        PragmaOp::SchemaVersion => vec!["schema_version".to_string()],
        PragmaOp::UserVersion => vec!["user_version".to_string()],
        PragmaOp::ApplicationId => vec!["application_id".to_string()],
        PragmaOp::Encoding => vec!["encoding".to_string()],
        PragmaOp::ForeignKeys => vec!["foreign_keys".to_string()],
        PragmaOp::DeferForeignKeys => vec!["defer_foreign_keys".to_string()],
        PragmaOp::RecursiveTriggers => vec!["recursive_triggers".to_string()],
        PragmaOp::SetForeignKeys(_)
        | PragmaOp::SetDeferForeignKeys(_)
        | PragmaOp::SetRecursiveTriggers(_) => Vec::new(),
        PragmaOp::ForeignKeyCheck | PragmaOp::ForeignKeyCheckTable(_) => vec![
            "table".to_string(),
            "rowid".to_string(),
            "parent".to_string(),
            "fkid".to_string(),
        ],
        PragmaOp::ForeignKeyList(_) => vec![
            "id".to_string(),
            "seq".to_string(),
            "table".to_string(),
            "from".to_string(),
            "to".to_string(),
            "on_update".to_string(),
            "on_delete".to_string(),
            "match".to_string(),
        ],
        PragmaOp::CacheSize => vec!["cache_size".to_string()],
        PragmaOp::TableInfo(_) => vec![
            "cid".to_string(),
            "name".to_string(),
            "type".to_string(),
            "notnull".to_string(),
            "dflt_value".to_string(),
            "pk".to_string(),
        ],
        PragmaOp::TableXInfo(_) => vec![
            "cid".to_string(),
            "name".to_string(),
            "type".to_string(),
            "notnull".to_string(),
            "dflt_value".to_string(),
            "pk".to_string(),
            "hidden".to_string(),
        ],
        PragmaOp::IndexList(_) => vec![
            "seq".to_string(),
            "name".to_string(),
            "unique".to_string(),
            "origin".to_string(),
            "partial".to_string(),
        ],
        PragmaOp::IndexInfo(_) => vec!["seqno".to_string(), "cid".to_string(), "name".to_string()],
        PragmaOp::IndexXInfo(_) => vec![
            "seqno".to_string(),
            "cid".to_string(),
            "name".to_string(),
            "desc".to_string(),
            "coll".to_string(),
            "key".to_string(),
        ],
        PragmaOp::DatabaseList => vec!["seq".to_string(), "name".to_string(), "file".to_string()],
        PragmaOp::BusyTimeout | PragmaOp::SetBusyTimeout(_) => vec!["timeout".to_string()],
        PragmaOp::IntegrityCheck => vec!["integrity_check".to_string()],
        PragmaOp::LockingMode | PragmaOp::SetLockingMode(_) => vec!["locking_mode".to_string()],
        PragmaOp::Fullfsync => vec!["fullfsync".to_string()],
        PragmaOp::TempStore => vec!["temp_store".to_string()],
        PragmaOp::MmapSize => vec!["mmap_size".to_string()],
        PragmaOp::Threads => vec!["threads".to_string()],
        PragmaOp::TrustedSchema => vec!["trusted_schema".to_string()],
        PragmaOp::BsqliteFastPaths | PragmaOp::SetBsqliteFastPaths(_) => {
            vec!["bsqlite_fast_paths".to_string()]
        }
        PragmaOp::SetSynchronous(_)
        | PragmaOp::SetUserVersion(_)
        | PragmaOp::SetApplicationId(_)
        | PragmaOp::SetPageSize(_)
        | PragmaOp::SetCacheSize(_)
        | PragmaOp::SetFullfsync(_)
        | PragmaOp::SetTempStore(_)
        | PragmaOp::SetTrustedSchema(_) => Vec::new(),
    }
}

pub fn pragma_columns(op: &PragmaOp) -> Vec<ColSpec> {
    let mut cols: Vec<ColSpec> = Vec::new();
    for name in pragma_labels(op).iter() {
        cols.push(result_column(
            CompactString::from(name),
            Affinity::None,
            Collation::Binary,
            cols.len() as u64,
        ));
    }
    cols
}

pub fn pragma_output(
    op: &PragmaOp,
    values: Vec<OwnedVal>,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    if matches!(out.destination, Destination::Typed) {
        out.cells = values;
        return Ok(());
    }
    if matches!(out.destination, Destination::Discard) {
        return Ok(());
    }
    if header {
        let names = pragma_labels(op);
        for k in 0..names.len() as u64 {
            if k > 0 {
                put_byte(out, b'\t')?;
            }
            put_bytes(out, names[k as usize].as_bytes())?;
        }
        put_byte(out, b'\n')?;
    }
    render_vals(&values, out)
}

// Connection-local setters use the snapshot reader too. Only a real
// database edit or a checkpoint needs an exclusive database descriptor.
pub fn local_pragma(
    op: &PragmaOp,
    h: DbHeader,
    pages: u64,
    cfg: &mut Settings,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    let value = match op {
        PragmaOp::JournalMode => OwnedVal::Text(
            (if journal_mode(h) == MainMode::Wal {
                "wal".to_string()
            } else {
                "delete".to_string()
            })
            .as_bytes()
            .to_vec(),
        ),
        PragmaOp::Synchronous => OwnedVal::Int(match cfg.sync {
            SyncPolicy::Off => 0,
            SyncPolicy::AppleWal | SyncPolicy::Normal => 1,
            SyncPolicy::Full | SyncPolicy::Default | SyncPolicy::WalPending => 2,
            SyncPolicy::Extra => 3,
        }),
        PragmaOp::SetSynchronous(policy) => {
            cfg.sync = *policy;
            return Ok(());
        }
        // fullfsync defaults to OFF (ordered drain); ON uses F_FULLFSYNC / fsync.
        PragmaOp::Fullfsync => OwnedVal::Int(if cfg.fullfsync { 1 } else { 0 }),
        PragmaOp::SetFullfsync(on) => {
            cfg.fullfsync = *on;
            return Ok(());
        }
        // DEFAULT and FILE both spill large sorts to an unlinked file.
        PragmaOp::TempStore => OwnedVal::Int(cfg.temp_store as i64),
        PragmaOp::SetTempStore(n) => {
            cfg.temp_store = *n;
            return Ok(());
        }
        PragmaOp::LockingMode => OwnedVal::Text(
            (if cfg.exclusive {
                "exclusive".to_string()
            } else {
                "normal".to_string()
            })
            .as_bytes()
            .to_vec(),
        ),
        PragmaOp::MmapSize => OwnedVal::Int(0),
        PragmaOp::Threads => OwnedVal::Int(0),
        PragmaOp::SetWalAutocheckpoint(n) => {
            cfg.threshold = *n;
            OwnedVal::Int(*n as i64)
        }
        PragmaOp::WalAutocheckpoint => OwnedVal::Int(cfg.threshold as i64),
        PragmaOp::PageSize => OwnedVal::Int(h.page_size as i64),
        PragmaOp::PageCount => OwnedVal::Int(pages as i64),
        PragmaOp::FreelistCount => OwnedVal::Int(h.freelist_pages as i64),
        PragmaOp::SchemaVersion => OwnedVal::Int(h.schema_cookie as i32 as i64),
        PragmaOp::UserVersion => OwnedVal::Int(h.user_version as i32 as i64),
        PragmaOp::ApplicationId => OwnedVal::Int(h.application_id as i32 as i64),
        PragmaOp::Encoding => OwnedVal::Text("UTF-8".as_bytes().to_vec()),
        _ => return Err(Error::Unsupported),
    };
    pragma_output(op, vec![value], header, out)
}

/// SQLite never keeps fewer page buffers than this, whatever the setting.
pub const MIN_CACHE_FRAMES: u64 = 10;

/// N pages, or -N KiB of page buffers, within MIN_CACHE_FRAMES..32768.
pub fn cache_frames(n: i64, page: u64) -> u64 {
    let want = if n >= 0 {
        n as u64
    } else {
        let kib = 0u64.wrapping_sub(n as u64);
        let cap_kib = (32768 * page) / 1024;
        if kib >= cap_kib {
            32768
        } else {
            (kib * 1024) / page
        }
    };
    MIN_CACHE_FRAMES.max(want).min(32768)
}

// The getter answers the last setting, or the default budget in KiB. A
// lower setting evicts at once; a private page spills rather than drops.
pub fn cache_pragma(
    p: &mut Pager,
    op: &PragmaOp,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    if let PragmaOp::SetCacheSize(n) = op {
        {
            let frames = cache_frames(*n, p.pool.geometry.size);
            resize_pool(p, frames)
        }?;
        p.cache_size = Some(*n);
        return Ok(());
    }
    let n = p
        .cache_size
        .unwrap_or_else(|| 0 - (data_budget(p.lease.access) / 1024) as i64);
    pragma_output(op, vec![OwnedVal::Int(n)], header, out)
}
