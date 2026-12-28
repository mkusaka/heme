use super::*;

// FTS5 virtual table tests: DDL, shadow-table locks, trigger sync and scope,
// MATCH parsing and queries, unicode61 and Porter stemming, V2 tombstones,
// transactions, compaction, zero-allocation helpers, seeded property checks,
// and bidirectional stock sqlite3 interop.
// Shared constants and types
pub const FTS5_TOMB_HEADER_BYTES: u64 = 8;

pub const FTS5_TOMB_ROWID_BASE: i64 = 9_007_199_254_740_992;

pub const FTS5_SMALL_PGSZ: i64 = 64;

pub const FTS5_ONE_MIB: u64 = 1_048_576;

pub const FTS5_STATEMENT_CAP: u64 = 128;

pub const FTS5_CTE_CAP_COUNT: u64 = 125;

#[derive(Clone, Copy, Debug)]
pub enum Fts5ErrorKind {
    Sql,
    Unsupported,
    NotFound,
    Ambiguous,
    Corrupt,
    Constraint,
    ResourceLimit,
    Full,
    Any,
}

impl Fts5ErrorKind {
    pub fn matches(self, err: Error) -> bool {
        match self {
            Fts5ErrorKind::Sql => matches!(err, Error::Sql(_)),
            Fts5ErrorKind::Unsupported => matches!(err, Error::Unsupported),
            Fts5ErrorKind::NotFound => matches!(err, Error::NotFound),
            Fts5ErrorKind::Ambiguous => matches!(err, Error::Ambiguous),
            Fts5ErrorKind::Corrupt => matches!(err, Error::Corrupt),
            Fts5ErrorKind::Constraint => matches!(err, Error::Constraint),
            Fts5ErrorKind::ResourceLimit => matches!(err, Error::ResourceLimit),
            Fts5ErrorKind::Full => matches!(err, Error::Full),
            Fts5ErrorKind::Any => true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Fts5Outcome {
    Fits,
    OverLimit,
}

#[derive(Clone, Copy, Debug)]
pub enum Fts5AtomKind {
    TokenChar,
    Separator,
    Diacritic,
}

#[derive(Debug)]
pub struct Fts5Atom {
    pub raw: Str,
    pub kind: Fts5AtomKind,
    pub folded: [Str; 3],
}

#[derive(Clone, Copy, Debug)]
pub enum Fts5ColumnScope {
    All,
    First,
}

#[derive(Clone, Copy, Debug)]
pub enum Fts5MatchKind {
    Exact,
    Prefix,
}

#[derive(Clone, Copy, Debug)]
pub enum Fts5QueryItem {
    Word,
    QuotedPair,
    Empty,
    JoinedPair,
}

#[derive(Clone, Copy, Debug)]
pub enum Fts5DocOp {
    Insert,
    Update,
    Delete,
    Savepoint,
}

#[derive(Clone, Debug)]
pub struct Fts5RefDoc {
    pub id: i64,
    pub col_a: Vec<Str>,
    pub col_b: Vec<Str>,
}

#[derive(Debug)]
pub struct Fts5RefPhrase {
    pub tokens: Vec<Str>,
    pub prefix: bool,
}

#[derive(Debug)]
pub struct Fts5ShadowStats {
    pub avg_hex: Str,
    pub seg_count: i64,
    pub doc_count: i64,
}

// Shared SQL and vector tables
pub static FTS5_NOTES_SCHEMA_SQL: std::sync::LazyLock<[Str; 11]> = std::sync::LazyLock::new(|| {
    [
        Str::lit(
            "CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY AUTOINCREMENT, created_ms INTEGER NOT NULL, draft_text TEXT NOT NULL, body_text TEXT NOT NULL, source_tag TEXT NOT NULL, author_name TEXT NOT NULL, read_ms INTEGER NOT NULL, index_ms INTEGER NOT NULL, word_count INTEGER NOT NULL)",
        ),
        Str::lit(
            "CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(body_text, source_tag, content='notes', content_rowid='id')",
        ),
        Str::lit(
            "CREATE TRIGGER IF NOT EXISTS notes_ai AFTER INSERT ON notes BEGIN INSERT INTO notes_fts(rowid, body_text, source_tag) VALUES (new.id, new.body_text, new.source_tag); END",
        ),
        Str::lit(
            "CREATE TRIGGER IF NOT EXISTS notes_ad AFTER DELETE ON notes BEGIN INSERT INTO notes_fts(notes_fts, rowid, body_text, source_tag) VALUES('delete', old.id, old.body_text, old.source_tag); END",
        ),
        Str::lit(
            "CREATE TRIGGER IF NOT EXISTS notes_au AFTER UPDATE ON notes BEGIN INSERT INTO notes_fts(notes_fts, rowid, body_text, source_tag) VALUES('delete', old.id, old.body_text, old.source_tag); INSERT INTO notes_fts(rowid, body_text, source_tag) VALUES (new.id, new.body_text, new.source_tag); END",
        ),
        Str::lit("CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)"),
        Str::lit("ALTER TABLE notes ADD COLUMN attachment_path TEXT NOT NULL DEFAULT ''"),
        Str::lit("ALTER TABLE notes ADD COLUMN attachment_bytes INTEGER NOT NULL DEFAULT 0"),
        Str::lit("ALTER TABLE notes ADD COLUMN prev_body_text TEXT NOT NULL DEFAULT ''"),
        Str::lit("ALTER TABLE notes ADD COLUMN format_ms INTEGER NOT NULL DEFAULT 0"),
        Str::lit("PRAGMA user_version = 2"),
    ]
});

pub static FTS5_DDL_ERROR_CASES: std::sync::LazyLock<[(Str, Fts5ErrorKind); 18]> =
    std::sync::LazyLock::new(|| {
        [
            (
                Str::lit("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', tokenize='trigram')"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit(
                    "CREATE VIRTUAL TABLE vt USING fts5(x, content='t', tokenize='porter trigram')",
                ),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE vt USING rtree(id, x0, x1)"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE vt USING fts5(x, contentless_delete=1)"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit(
                    "CREATE VIRTUAL TABLE vt USING fts5(x, content='t', contentless_delete=1)",
                ),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE vt USING fts5(x, content='', contentless_delete=2)"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit(
                    "CREATE VIRTUAL TABLE vt USING fts5(x, content='t', tokenize='unicode61 remove_diacritics 3')",
                ),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', prefix='2')"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE vt USING fts5(x UNINDEXED, content='t')"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', columnsize=0)"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', detail=none)"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', unknown_opt=1)"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE temp.vt USING fts5(x, content='t')"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE d1 USING fts5(x, x, content='t')"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE d2 USING fts5(d2, content='t')"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE d3 USING fts5(rank, content='t')"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE d4 USING fts5(rowid, content='t')"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE d5 USING fts5(content='t')"),
                Fts5ErrorKind::Sql,
            ),
        ]
    });

pub static FTS5_DIRECT_DML_ERRORS: std::sync::LazyLock<[(Str, Fts5ErrorKind); 6]> =
    std::sync::LazyLock::new(|| {
        [
            (Str::lit("DROP TABLE ft_data"), Fts5ErrorKind::Unsupported),
            (
                Str::lit("ALTER TABLE ft ADD COLUMN c TEXT"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("ALTER TABLE ft_data ADD COLUMN c TEXT"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("UPDATE ft SET a = 'x'"),
                Fts5ErrorKind::Unsupported,
            ),
            (Str::lit("DELETE FROM ft"), Fts5ErrorKind::Sql),
            (
                Str::lit("INSERT INTO ft(a) VALUES('x') RETURNING a"),
                Fts5ErrorKind::Unsupported,
            ),
        ]
    });

pub static FTS5_MATCH_ERROR_CASES: std::sync::LazyLock<[(Str, Fts5ErrorKind); 10]> =
    std::sync::LazyLock::new(|| {
        [
            (
                Str::lit("SELECT rowid FROM f WHERE f MATCH ''"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("SELECT rowid FROM f WHERE f MATCH '   '"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("SELECT rowid FROM f WHERE f MATCH NULL"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("SELECT rowid FROM f WHERE f MATCH '\"unterminated'"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("SELECT rowid FROM f WHERE f MATCH '*'"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("SELECT rowid FROM f WHERE f MATCH 'a OR b'"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("SELECT rowid FROM f WHERE f MATCH 'a NOT b'"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("SELECT rowid FROM f WHERE f MATCH 'NEAR(a b)'"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("SELECT rowid FROM f WHERE NOT (f MATCH 'a')"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("SELECT rowid FROM f WHERE f MATCH 'a' OR f MATCH 'b'"),
                Fts5ErrorKind::Unsupported,
            ),
        ]
    });

pub static FTS5_LOCK_ERROR_CASES: std::sync::LazyLock<[(Str, Fts5ErrorKind); 15]> =
    std::sync::LazyLock::new(|| {
        [
            (
                Str::lit("CREATE VIRTUAL TABLE rank USING fts5(x, content='t')"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("CREATE VIRTUAL TABLE RANK USING fts5(x, content='t')"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit(
                    "CREATE VIRTUAL TABLE bt1 USING fts5(x, content='t', tokenize='unicode61 \"remove_diacritics\" 1')",
                ),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit(
                    "CREATE VIRTUAL TABLE bt2 USING fts5(x, content='t', tokenize='unicode61 remove_diacritics \"1\"')",
                ),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE INDEX ix_sh ON f_docsize(sz)"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE TRIGGER tr_sh AFTER INSERT ON f_docsize BEGIN SELECT 1; END"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE TABLE bad_fk(id INTEGER REFERENCES f_data(id))"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("DELETE FROM f_data WHERE id = 10"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("UPDATE f_config SET v = 5 WHERE k = 'version'"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("INSERT INTO f_docsize VALUES(99, X'0000')"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("INSERT INTO f(f, rank) VALUES('pgsz', 16)"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("INSERT INTO f(f, rank) VALUES('pgsz', 70000)"),
                Fts5ErrorKind::Sql,
            ),
            (
                Str::lit("CREATE TABLE g(x TEXT, y GENERATED ALWAYS AS (x MATCH 'foo'))"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("CREATE INDEX ix_m ON t(a) WHERE a MATCH 'foo'"),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("UPDATE t SET b = 'x' WHERE a MATCH 'foo'"),
                Fts5ErrorKind::Unsupported,
            ),
        ]
    });

pub static FTS5_CONFLICT_ERROR_SQL: std::sync::LazyLock<[Str; 6]> =
    std::sync::LazyLock::new(|| {
        [
            Str::lit("INSERT OR IGNORE INTO ft(rowid, body) VALUES(1, 'gamma')"),
            Str::lit("INSERT OR REPLACE INTO ft(rowid, body) VALUES(1, 'gamma')"),
            Str::lit("REPLACE INTO ft(rowid, body) VALUES(2, 'gamma')"),
            Str::lit("INSERT OR ABORT INTO ft(rowid, body) VALUES(2, 'gamma')"),
            Str::lit("INSERT OR FAIL INTO ft(rowid, body) VALUES(2, 'gamma')"),
            Str::lit("INSERT OR ROLLBACK INTO ft(rowid, body) VALUES(2, 'gamma')"),
        ]
    });

pub static FTS5_DRIFT_SLICE_CASES: std::sync::LazyLock<[(Str, u32, Str); 14]> =
    std::sync::LazyLock::new(|| {
        [
            (
                Str::lit(
                    "SELECT body FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid ASC LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT body FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid DESC LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT * FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT foff.* FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT a.* FROM foff AS a WHERE foff MATCH 'alpha' ORDER BY rowid DESC LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit("SELECT * FROM foff WHERE foff MATCH 'alpha' AND rowid = 2"),
                0,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT *, (SELECT 1) FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT rowid AS rid, * FROM foff WHERE foff MATCH 'alpha' ORDER BY rid LIMIT 1 OFFSET 1",
                ),
                1,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT rowid AS rid, * FROM foff WHERE foff MATCH 'alpha' ORDER BY rid DESC LIMIT 1 OFFSET 1",
                ),
                1,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT rowid, * FROM foff WHERE foff MATCH 'alpha' ORDER BY 1 LIMIT 1 OFFSET 1",
                ),
                1,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT *, rowid FROM foff WHERE foff MATCH 'alpha' ORDER BY 2 DESC LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT * FROM foff WHERE foff MATCH 'alpha' AND EXISTS (SELECT 1) ORDER BY rowid LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT * FROM foff WHERE foff MATCH 'alpha' AND NOT EXISTS (SELECT 1 WHERE 0) ORDER BY rowid LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha 2"),
            ),
            (
                Str::lit(
                    "SELECT * FROM foff WHERE foff MATCH 'alpha' AND (SELECT 1) ORDER BY rowid LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha 2"),
            ),
        ]
    });

pub static FTS5_DRIFT_EMPTY_SQL: std::sync::LazyLock<[Str; 4]> = std::sync::LazyLock::new(|| {
    [
        Str::lit(
            "SELECT body FROM foff WHERE foff MATCH 'alpha' AND EXISTS (SELECT 1 WHERE 0) ORDER BY rowid LIMIT 1 OFFSET 1",
        ),
        Str::lit(
            "SELECT body FROM foff WHERE foff MATCH 'alpha' AND NOT EXISTS (SELECT 1) ORDER BY rowid LIMIT 1",
        ),
        Str::lit(
            "SELECT body FROM foff WHERE foff MATCH 'alpha' AND (SELECT 0) ORDER BY rowid LIMIT 1",
        ),
        Str::lit(
            "SELECT body FROM foff WHERE foff MATCH 'alpha' AND NOT (SELECT NULL) ORDER BY rowid LIMIT 1",
        ),
    ]
});

pub static FTS5_ALIAS_ORDER_CASES: std::sync::LazyLock<[(Str, u32, Str); 7]> =
    std::sync::LazyLock::new(|| {
        [
            (
                Str::lit(
                    "SELECT body AS rowid FROM fal WHERE fal MATCH 'alpha' ORDER BY rowid LIMIT 1",
                ),
                0,
                Str::lit("alpha a"),
            ),
            (
                Str::lit(
                    "SELECT body AS oid FROM fal WHERE fal MATCH 'alpha' ORDER BY oid LIMIT 1",
                ),
                0,
                Str::lit("alpha a"),
            ),
            (
                Str::lit(
                    "SELECT body AS rowid FROM fal WHERE fal MATCH 'alpha' ORDER BY fal.rowid LIMIT 1",
                ),
                0,
                Str::lit("alpha z"),
            ),
            (
                Str::lit(
                    "SELECT body AS rowid FROM fal WHERE fal MATCH 'alpha' ORDER BY rowid DESC LIMIT 1 OFFSET 1",
                ),
                0,
                Str::lit("alpha a"),
            ),
            (
                Str::lit(
                    "SELECT body AS rowid, * FROM fal WHERE fal MATCH 'alpha' ORDER BY rowid LIMIT 1",
                ),
                0,
                Str::lit("alpha a"),
            ),
            (
                Str::lit("SELECT * FROM fal WHERE fal MATCH 'alpha' ORDER BY 1 LIMIT 1"),
                0,
                Str::lit("alpha a"),
            ),
            (
                Str::lit(
                    "SELECT (SELECT 1) AS rowid, body FROM fal WHERE fal MATCH 'alpha' ORDER BY rowid, body LIMIT 1",
                ),
                1,
                Str::lit("alpha a"),
            ),
        ]
    });

pub static FTS5_RHS_SHADOW_SQL: std::sync::LazyLock<[Str; 8]> = std::sync::LazyLock::new(|| {
    [
        Str::lit("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH rowid)"),
        Str::lit("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH _rowid_)"),
        Str::lit("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH oid)"),
        Str::lit("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH rank)"),
        Str::lit("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH '1' || rank)"),
        Str::lit("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH f2.rowid)"),
        Str::lit("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH f2.rank)"),
        Str::lit("UPDATE qs SET n = (SELECT count(*) FROM f2 qs WHERE qs.f2 MATCH qs.rowid)"),
    ]
});

pub static FTS5_REAL_ROWID_CASES: std::sync::LazyLock<[(Str, i64); 6]> =
    std::sync::LazyLock::new(|| {
        [
            (Str::lit("SELECT rowid FROM df WHERE rowid = 1.0"), 1),
            (Str::lit("SELECT rowid FROM df WHERE rowid IS 1.0"), 1),
            (Str::lit("SELECT rowid FROM df WHERE rowid = '1.0'"), 1),
            (Str::lit("SELECT rowid FROM df WHERE rowid = '1e0'"), 1),
            (Str::lit("SELECT rowid FROM df WHERE rowid = -0.0"), 0),
            (
                Str::lit("SELECT rowid FROM df WHERE rowid = -9223372036854775808.0"),
                i64::MIN,
            ),
        ]
    });

pub static FTS5_BAD_TRIGGER_SQL: std::sync::LazyLock<[Str; 6]> = std::sync::LazyLock::new(|| {
    [
        Str::lit(
            "CREATE TRIGGER tr_param AFTER INSERT ON t WHEN EXISTS (SELECT ?1) BEGIN SELECT 1; END",
        ),
        Str::lit(
            "CREATE TRIGGER tr_bad_del AFTER INSERT ON t BEGIN DELETE FROM log WHERE tag = (SELECT FROM); END",
        ),
        Str::lit(
            "CREATE TRIGGER tr_bad_union AFTER INSERT ON t WHEN EXISTS (SELECT 1 UNION SELECT 1 FROM (SELECT FROM)) BEGIN SELECT 1; END",
        ),
        Str::lit(
            "CREATE TRIGGER tr_bad_deep AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM (SELECT 1 FROM (SELECT ?1))) BEGIN SELECT 1; END",
        ),
        Str::lit(
            "CREATE TRIGGER tr_bad_cte AFTER INSERT ON t BEGIN DELETE FROM log WHERE tag = (WITH c AS (SELECT 1 FROM (SELECT ?1)) SELECT 1 FROM c); END",
        ),
        Str::lit(
            "CREATE TRIGGER tr_bad_expr AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM (SELECT 1 FROM (SELECT 1 + ))) BEGIN SELECT 1; END",
        ),
    ]
});

pub static FTS5_OUTER_SCOPE_CASES: std::sync::LazyLock<[(Str, u64, u64, Fts5Outcome); 8]> =
    std::sync::LazyLock::new(|| {
        [
            (
                Str::lit("SELECT 1 WHERE NEW.a = 1"),
                4,
                0,
                Fts5Outcome::Fits,
            ),
            (
                Str::lit("SELECT 1 WHERE NEW.a = 1"),
                4,
                1,
                Fts5Outcome::OverLimit,
            ),
            (
                Str::lit("SELECT 1 WHERE EXISTS (SELECT 1 WHERE NEW.a = 1)"),
                5,
                1,
                Fts5Outcome::OverLimit,
            ),
            (
                Str::lit("SELECT 1 WHERE EXISTS (SELECT 1 WHERE NEW.a = 1)"),
                5,
                0,
                Fts5Outcome::Fits,
            ),
            (
                Str::lit("SELECT 1 FROM (SELECT 1 WHERE NEW.a = 1)"),
                5,
                1,
                Fts5Outcome::OverLimit,
            ),
            (
                Str::lit("SELECT 1 UNION ALL SELECT 2 WHERE NEW.a = 1"),
                5,
                1,
                Fts5Outcome::OverLimit,
            ),
            (
                Str::lit("WITH c AS (SELECT 1 AS v WHERE NEW.a = 1) SELECT v FROM c"),
                5,
                1,
                Fts5Outcome::OverLimit,
            ),
            (
                Str::lit("WITH c AS (SELECT 1 AS v WHERE NEW.a = 1) SELECT v FROM c"),
                5,
                0,
                Fts5Outcome::Fits,
            ),
        ]
    });

pub static FTS5_TRIGGER_DELETE_ERRORS: std::sync::LazyLock<[(Str, Str, Fts5ErrorKind); 7]> =
    std::sync::LazyLock::new(|| {
        [
            (
                Str::lit("tr_del_corr"),
                Str::lit(
                    "CREATE TRIGGER tr_del_corr AFTER INSERT ON t_r5 BEGIN DELETE FROM del_tgt WHERE EXISTS (SELECT 1 WHERE del_tgt.x = 1); END",
                ),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("tr_del_corr_new"),
                Str::lit(
                    "CREATE TRIGGER tr_del_corr_new AFTER INSERT ON t_r5 BEGIN DELETE FROM del_tgt WHERE EXISTS (SELECT 1 WHERE del_tgt.x = NEW.x); END",
                ),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("tr_del_corr_fts"),
                Str::lit(
                    "CREATE TRIGGER tr_del_corr_fts AFTER INSERT ON t_r5 BEGIN DELETE FROM del_fts WHERE EXISTS (SELECT 1 WHERE del_fts.x = 1); END",
                ),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("tr_del_corr_tbl_new"),
                Str::lit(
                    "CREATE TRIGGER tr_del_corr_tbl_new AFTER INSERT ON t_r5 BEGIN DELETE FROM \"new\" WHERE EXISTS (SELECT 1 WHERE new.z = 1); END",
                ),
                Fts5ErrorKind::Unsupported,
            ),
            (
                Str::lit("tr_del_bad_ref"),
                Str::lit(
                    "CREATE TRIGGER tr_del_bad_ref AFTER INSERT ON t_r5 BEGIN DELETE FROM del_tgt WHERE EXISTS (SELECT 1 WHERE no_such_tbl.x = 1); END",
                ),
                Fts5ErrorKind::NotFound,
            ),
            (
                Str::lit("tr_del_nested_bad"),
                Str::lit(
                    "CREATE TRIGGER tr_del_nested_bad AFTER INSERT ON t_r5 BEGIN DELETE FROM del_tgt WHERE EXISTS (SELECT 1 FROM u_cn AS a WHERE EXISTS (SELECT 1 FROM u_ce AS b WHERE b.x = a.x) AND no_such_tbl.x = 1); END",
                ),
                Fts5ErrorKind::NotFound,
            ),
            (
                Str::lit("tr_del_corr_sql"),
                Str::lit(
                    "CREATE TRIGGER tr_del_corr_sql AFTER INSERT ON t_r5 BEGIN DELETE FROM del_tgt WHERE EXISTS (SELECT del_tgt.x UNION ALL SELECT 1 ORDER BY 3); END",
                ),
                Fts5ErrorKind::Sql,
            ),
        ]
    });

pub const FTS5_TOMB_BAD_SHAPES: [(u64, u8); 9] = [
    (7, 4),
    (16, 0),
    (16, 1),
    (16, 2),
    (16, 255),
    (8, 4),
    (14, 4),
    (12, 8),
    (20, 8),
];

pub static FTS5_PORTER_VECTORS: std::sync::LazyLock<[(Str, Str); 99]> =
    std::sync::LazyLock::new(|| {
        [
            (Str::lit("caresses"), Str::lit("caress")),
            (Str::lit("ponies"), Str::lit("poni")),
            (Str::lit("ties"), Str::lit("ti")),
            (Str::lit("caress"), Str::lit("caress")),
            (Str::lit("cats"), Str::lit("cat")),
            (Str::lit("feed"), Str::lit("feed")),
            (Str::lit("agreed"), Str::lit("agre")),
            (Str::lit("plastered"), Str::lit("plaster")),
            (Str::lit("bled"), Str::lit("bled")),
            (Str::lit("motoring"), Str::lit("motor")),
            (Str::lit("sing"), Str::lit("sing")),
            (Str::lit("conflated"), Str::lit("conflat")),
            (Str::lit("troubled"), Str::lit("troubl")),
            (Str::lit("sized"), Str::lit("size")),
            (Str::lit("hopping"), Str::lit("hop")),
            (Str::lit("tanned"), Str::lit("tan")),
            (Str::lit("falling"), Str::lit("fall")),
            (Str::lit("hissing"), Str::lit("hiss")),
            (Str::lit("fizzed"), Str::lit("fizz")),
            (Str::lit("failing"), Str::lit("fail")),
            (Str::lit("filing"), Str::lit("file")),
            (Str::lit("happy"), Str::lit("happi")),
            (Str::lit("sky"), Str::lit("sky")),
            (Str::lit("relational"), Str::lit("relat")),
            (Str::lit("conditional"), Str::lit("condit")),
            (Str::lit("rational"), Str::lit("ration")),
            (Str::lit("valenci"), Str::lit("valenc")),
            (Str::lit("hesitanci"), Str::lit("hesit")),
            (Str::lit("digitizer"), Str::lit("digit")),
            (Str::lit("conformabli"), Str::lit("conform")),
            (Str::lit("radicalli"), Str::lit("radic")),
            (Str::lit("differentli"), Str::lit("differ")),
            (Str::lit("vileli"), Str::lit("vile")),
            (Str::lit("analogousli"), Str::lit("analog")),
            (Str::lit("vietnamization"), Str::lit("vietnam")),
            (Str::lit("predication"), Str::lit("predic")),
            (Str::lit("operator"), Str::lit("oper")),
            (Str::lit("feudalism"), Str::lit("feudal")),
            (Str::lit("decisiveness"), Str::lit("decis")),
            (Str::lit("hopefulness"), Str::lit("hope")),
            (Str::lit("callousness"), Str::lit("callous")),
            (Str::lit("formaliti"), Str::lit("formal")),
            (Str::lit("sensitiviti"), Str::lit("sensit")),
            (Str::lit("sensibiliti"), Str::lit("sensibl")),
            (Str::lit("triplicate"), Str::lit("triplic")),
            (Str::lit("formative"), Str::lit("form")),
            (Str::lit("formalize"), Str::lit("formal")),
            (Str::lit("electriciti"), Str::lit("electr")),
            (Str::lit("electrical"), Str::lit("electr")),
            (Str::lit("hopeful"), Str::lit("hope")),
            (Str::lit("goodness"), Str::lit("good")),
            (Str::lit("revival"), Str::lit("reviv")),
            (Str::lit("allowance"), Str::lit("allow")),
            (Str::lit("inference"), Str::lit("infer")),
            (Str::lit("airliner"), Str::lit("airlin")),
            (Str::lit("gyroscopic"), Str::lit("gyroscop")),
            (Str::lit("adjustable"), Str::lit("adjust")),
            (Str::lit("defensible"), Str::lit("defens")),
            (Str::lit("irritant"), Str::lit("irrit")),
            (Str::lit("replacement"), Str::lit("replac")),
            (Str::lit("adjustment"), Str::lit("adjust")),
            (Str::lit("dependent"), Str::lit("depend")),
            (Str::lit("adoption"), Str::lit("adopt")),
            (Str::lit("homologou"), Str::lit("homolog")),
            (Str::lit("communism"), Str::lit("commun")),
            (Str::lit("activate"), Str::lit("activ")),
            (Str::lit("angulariti"), Str::lit("angular")),
            (Str::lit("homologous"), Str::lit("homolog")),
            (Str::lit("effective"), Str::lit("effect")),
            (Str::lit("bowdlerize"), Str::lit("bowdler")),
            (Str::lit("probate"), Str::lit("probat")),
            (Str::lit("rate"), Str::lit("rate")),
            (Str::lit("cease"), Str::lit("ceas")),
            (Str::lit("controll"), Str::lit("control")),
            (Str::lit("roll"), Str::lit("roll")),
            (Str::lit("a"), Str::lit("a")),
            (Str::lit("ab"), Str::lit("ab")),
            (Str::lit("aed"), Str::lit("a")),
            (Str::lit("ing"), Str::lit("ing")),
            (Str::lit("ed"), Str::lit("ed")),
            (Str::lit("running"), Str::lit("run")),
            (Str::lit("runner"), Str::lit("runner")),
            (Str::lit("runs"), Str::lit("run")),
            (Str::lit("café"), Str::lit("cafe")),
            (Str::lit("naïve"), Str::lit("naiv")),
            (Str::lit("résumé"), Str::lit("resum")),
            (Str::lit("ǖǘǚǜ"), Str::lit("uuuu")),
            (Str::lit("ǟ"), Str::lit("a")),
            (Str::lit("ǭ"), Str::lit("o")),
            (Str::lit("ǻ"), Str::lit("a")),
            (Str::lit("ȫ"), Str::lit("o")),
            (Str::lit("ế"), Str::lit("e")),
            (Str::lit("ệ"), Str::lit("e")),
            (Str::lit("ở"), Str::lit("o")),
            (Str::lit("ự"), Str::lit("u")),
            (Str::lit("ᾄ"), Str::lit("ᾄ")),
            (
                Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaas"),
                Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaas"),
            ),
            (
                Str::lit("runningaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
                Str::lit("runningaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            ),
            (
                Str::lit("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxes"),
                Str::lit("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxe"),
            ),
        ]
    });

pub const FTS5_VARINT_BOUNDARIES: [u64; 10] = [
    127,
    128,
    16_383,
    16_384,
    0x1f_ffff,
    0x20_0000,
    0xffff_ffff,
    0x00ff_ffff_ffff_ffff,
    0x7fff_ffff_ffff_ffff,
    u64::MAX,
];

pub const FTS5_EDGE_ROWIDS: [i64; 10] = [i64::MIN, -5, -1, 0, 1, 2, 3, 4, 5_000_000_000, i64::MAX];

pub static FTS5_VOCAB: std::sync::LazyLock<[Str; 8]> = std::sync::LazyLock::new(|| {
    [
        Str::lit("alpha"),
        Str::lit("alpine"),
        Str::lit("beta"),
        Str::lit("gamma"),
        Str::lit("delta"),
        Str::lit("and"),
        Str::lit("or"),
        Str::lit("near"),
    ]
});

pub const FTS5_QUERY_ITEMS: [Fts5QueryItem; 4] = [
    Fts5QueryItem::Word,
    Fts5QueryItem::QuotedPair,
    Fts5QueryItem::Empty,
    Fts5QueryItem::JoinedPair,
];

pub const FTS5_NONEMPTY_QUERY_ITEMS: [Fts5QueryItem; 3] = [
    Fts5QueryItem::Word,
    Fts5QueryItem::QuotedPair,
    Fts5QueryItem::JoinedPair,
];

pub const FTS5_DOC_OPS: [Fts5DocOp; 4] = [
    Fts5DocOp::Insert,
    Fts5DocOp::Update,
    Fts5DocOp::Delete,
    Fts5DocOp::Savepoint,
];

pub static FTS5_PORTER_SUFFIXES: std::sync::LazyLock<[Str; 12]> = std::sync::LazyLock::new(|| {
    [
        Str::lit("sses"),
        Str::lit("ies"),
        Str::lit("ss"),
        Str::lit("s"),
        Str::lit("eed"),
        Str::lit("ed"),
        Str::lit("ing"),
        Str::lit("y"),
        Str::lit("ational"),
        Str::lit("ness"),
        Str::lit("ment"),
        Str::lit("ll"),
    ]
});

// SQLite FTS5 Porter step 1a vectors including bare suffixes (stock sqlite3 3.45.1:
// sses -> sse, ies -> ie, asses -> ass, ties -> ti).
pub static FTS5_PORTER_STEP1A_CASES: std::sync::LazyLock<[(Str, Str); 20]> =
    std::sync::LazyLock::new(|| {
        [
            (Str::new(), Str::new()),
            (Str::lit("a"), Str::lit("a")),
            (Str::lit("s"), Str::lit("s")),
            (Str::lit("ss"), Str::lit("ss")),
            (Str::lit("es"), Str::lit("e")),
            (Str::lit("as"), Str::lit("a")),
            (Str::lit("ies"), Str::lit("ie")),
            (Str::lit("ses"), Str::lit("se")),
            (Str::lit("yes"), Str::lit("ye")),
            (Str::lit("sses"), Str::lit("sse")),
            (Str::lit("ases"), Str::lit("ase")),
            (Str::lit("ties"), Str::lit("ti")),
            (Str::lit("asses"), Str::lit("ass")),
            (Str::lit("cases"), Str::lit("case")),
            (Str::lit("pastes"), Str::lit("paste")),
            (Str::lit("caresses"), Str::lit("caress")),
            (Str::lit("ponies"), Str::lit("poni")),
            (Str::lit("caress"), Str::lit("caress")),
            (Str::lit("cats"), Str::lit("cat")),
            (Str::lit("boxes"), Str::lit("boxe")),
        ]
    });

// Unambiguous step 1a suffix drops after a non-empty stem ending in FTS5_PORTER_STEP1A_STEM_TAILS.
pub static FTS5_PORTER_STEP1A_SUFFIXES: std::sync::LazyLock<[(Str, u64); 6]> =
    std::sync::LazyLock::new(|| {
        [
            (Str::lit("sses"), 2),
            (Str::lit("ies"), 2),
            (Str::lit("es"), 1),
            (Str::lit("ss"), 0),
            (Str::lit("s"), 1),
            (Str::lit("t"), 0),
        ]
    });

pub const FTS5_PORTER_STEP1A_STEM_TAILS: &str = "acdgkmnprt";

pub static FTS5_ATOMS: std::sync::LazyLock<[Fts5Atom; 14]> = std::sync::LazyLock::new(|| {
    [
        Fts5Atom {
            raw: Str::lit("a"),
            kind: Fts5AtomKind::TokenChar,
            folded: [Str::lit("a"), Str::lit("a"), Str::lit("a")],
        },
        Fts5Atom {
            raw: Str::lit("Z"),
            kind: Fts5AtomKind::TokenChar,
            folded: [Str::lit("z"), Str::lit("z"), Str::lit("z")],
        },
        Fts5Atom {
            raw: Str::lit("7"),
            kind: Fts5AtomKind::TokenChar,
            folded: [Str::lit("7"), Str::lit("7"), Str::lit("7")],
        },
        Fts5Atom {
            raw: Str::lit("é"),
            kind: Fts5AtomKind::TokenChar,
            folded: [Str::lit("é"), Str::lit("e"), Str::lit("e")],
        },
        Fts5Atom {
            raw: Str::lit("É"),
            kind: Fts5AtomKind::TokenChar,
            folded: [Str::lit("é"), Str::lit("e"), Str::lit("e")],
        },
        Fts5Atom {
            raw: Str::lit("Ï"),
            kind: Fts5AtomKind::TokenChar,
            folded: [Str::lit("ï"), Str::lit("i"), Str::lit("i")],
        },
        Fts5Atom {
            raw: Str::lit("ǖ"),
            kind: Fts5AtomKind::TokenChar,
            folded: [Str::lit("ǖ"), Str::lit("ǖ"), Str::lit("u")],
        },
        Fts5Atom {
            raw: Str::lit("ế"),
            kind: Fts5AtomKind::TokenChar,
            folded: [Str::lit("ế"), Str::lit("ế"), Str::lit("e")],
        },
        Fts5Atom {
            raw: Str::lit(" "),
            kind: Fts5AtomKind::Separator,
            folded: [Str::new(), Str::new(), Str::new()],
        },
        Fts5Atom {
            raw: Str::lit("_"),
            kind: Fts5AtomKind::Separator,
            folded: [Str::new(), Str::new(), Str::new()],
        },
        Fts5Atom {
            raw: Str::lit("-"),
            kind: Fts5AtomKind::Separator,
            folded: [Str::new(), Str::new(), Str::new()],
        },
        Fts5Atom {
            raw: Str::lit("\u{0300}"),
            kind: Fts5AtomKind::Diacritic,
            folded: [Str::lit("\u{0300}"), Str::new(), Str::new()],
        },
        Fts5Atom {
            raw: Str::lit("\u{0301}"),
            kind: Fts5AtomKind::Diacritic,
            folded: [Str::lit("\u{0301}"), Str::new(), Str::new()],
        },
        Fts5Atom {
            raw: Str::lit("\u{0331}"),
            kind: Fts5AtomKind::Diacritic,
            folded: [Str::lit("\u{0331}"), Str::new(), Str::new()],
        },
    ]
});

pub static FTS5_UNSUPPORTED_MATCH_QUERIES: std::sync::LazyLock<[Str; 11]> =
    std::sync::LazyLock::new(|| {
        [
            Str::lit("alpha OR beta"),
            Str::lit("alpha NOT beta"),
            Str::lit("NEAR"),
            Str::lit("(alpha)"),
            Str::lit("alpha)"),
            Str::lit("{a}"),
            Str::lit("alpha}"),
            Str::lit("^alpha"),
            Str::lit("a:alpha"),
            Str::lit("alpha + beta"),
            Str::lit("-alpha"),
        ]
    });

pub static FTS5_MALFORMED_MATCH_QUERIES: std::sync::LazyLock<[Str; 11]> =
    std::sync::LazyLock::new(|| {
        [
            Str::new(),
            Str::lit("   "),
            Str::lit("\"unterminated"),
            Str::lit("AND"),
            Str::lit("AND alpha"),
            Str::lit("alpha AND"),
            Str::lit("alpha AND AND beta"),
            Str::lit("AND*"),
            Str::lit("OR*"),
            Str::lit("NOT*"),
            Str::lit("alpha ! beta"),
        ]
    });

// Helpers shared with sibling tests in namespace bsqlite (batch_tests, over_tests)
pub fn fts_t_ids(db: &mut Database, sql: &str, params: &[OwnedVal]) -> Result<Vec<i64>, Error> {
    let mut st = db.prepare(sql)?;
    let mut out: Vec<i64> = Vec::new();
    let res = 'try_1: {
        for i in 0..params.len() as u64 {
            match st.bind((i + 1) as u32, &params[i as usize].clone()) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        loop {
            match match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            } {
                StepResult::Row => {
                    let OwnedVal::Int(n) = (match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) else {
                        break 'try_1 Err(Error::Corrupt);
                    };
                    out.push(*n);
                }
                StepResult::Done => break,
            }
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = res {
        return Err(e);
    }
    Ok(out)
}

pub fn fts_t_exec(db: &mut Database, sql: &str) -> Result<(), Error> {
    let _ = db.exec(sql)?;
    Ok(())
}

pub fn fts_t_init_notes(db: &mut Database) -> Result<(), Error> {
    fts5_exec_all(db, &(*FTS5_NOTES_SCHEMA_SQL))
}

pub fn fts_t_has_stock_fts5() -> bool {
    if !b8_has_stock() {
        return false;
    }
    matches!(
        b8_stock(":memory:", "CREATE VIRTUAL TABLE f USING fts5(x);"),
        Ok(_)
    )
}

pub fn fts_t_str_at(
    db: &mut Database,
    sql: &str,
    row_idx: u64,
    col_idx: u32,
) -> Result<Str, Error> {
    let mut st = db.prepare(sql)?;
    let mut out = Str::new();
    let mut found = false;
    let mut r: u64 = 0;
    let res = 'try_2: {
        loop {
            match match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            } {
                StepResult::Row => {
                    if r == row_idx {
                        out = match match st.column(col_idx) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        } {
                            OwnedVal::Text(b) => bytes_to_str(b).unwrap_or_default(),
                            OwnedVal::Int(n) => Str::from(format!("{n}")),
                            OwnedVal::Null => Str::lit("<NULL>"),
                            _ => Str::lit("<OTHER>"),
                        };
                        found = true;
                        break;
                    }
                    r += 1;
                }
                StepResult::Done => break,
            }
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = res {
        return Err(e);
    }
    if !found {
        return Err(Error::NotFound);
    }
    Ok(out)
}

pub fn fts_t_rows_eq(got: &[i64], want: &[i64]) -> bool {
    got == want
}

// Local SQL, assertion, and stock sqlite3 helpers
pub fn fts5_exec_all(db: &mut Database, stmts: &[Str]) -> Result<(), Error> {
    for sql in stmts.iter() {
        fts_t_exec(db, sql)?;
    }
    Ok(())
}

pub fn fts5_stock_raw(db: &str, sql: &str) -> Result<Str, Error> {
    let mut cmd = command("/usr/bin/env");
    for &word in [
        "sqlite3",
        "-batch",
        "-tabs",
        "-cmd",
        ".dbconfig defensive off",
    ]
    .iter()
    {
        arg(&mut cmd, word);
    }
    arg(&mut cmd, db);
    arg(&mut cmd, sql);
    let out = match run_status(&cmd) {
        Ok(v) => v,
        Err(IoError { .. }) => return Err(Error::Io),
    };
    if !matches!(out.status, Exit::Code(0)) {
        return Err(Error::Io);
    }
    Ok(out.stdout)
}

pub fn fts5_row_count(db: &mut Database, sql: &str) -> Result<u64, Error> {
    let mut st = db.prepare(sql)?;
    let mut n: u64 = 0;
    let res = 'try_3: {
        while (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        }) == StepResult::Row
        {
            n += 1;
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = res {
        return Err(e);
    }
    Ok(n)
}

pub fn fts5_read_shadow_stats(db: &mut Database, table: &str) -> Result<Fts5ShadowStats, Error> {
    Ok(Fts5ShadowStats {
        avg_hex: fts_t_str_at(
            db,
            &Str::from(format!("SELECT hex(block) FROM {table}_data WHERE id = 1")),
            0,
            0,
        )?,
        seg_count: b10e_read_i64(
            db,
            &Str::from(format!("SELECT count(*) FROM {table}_data WHERE id > 10")),
        )?,
        doc_count: b10e_read_i64(
            db,
            &Str::from(format!("SELECT count(*) FROM {table}_docsize")),
        )?,
    })
}

pub fn fts5_build_cte_trigger(name: &str, event: &str, first_cte: &str, tail: &str) -> Str {
    let mut sql = Str::with_capacity(4096);
    sql.push_str(&Str::from(format!(
        "CREATE TRIGGER {name} AFTER {event} ON t_r5 WHEN EXISTS (WITH "
    )));
    for ci in 1..=FTS5_CTE_CAP_COUNT {
        if ci > 1 {
            sql.push_str(",");
        }
        if ci == 1 {
            sql.push_str(first_cte);
        } else {
            sql.push_str(&Str::from(format!("c{ci} AS (SELECT 1)")));
        }
    }
    sql.push_str(tail);
    sql
}

pub fn fts5_new_tomb_page(slots: u64, sz_key: u8) -> Vec<u8> {
    let mut page = vec![0; (FTS5_TOMB_HEADER_BYTES + slots * sz_key as u64) as usize];
    page[0] = sz_key;
    page
}

pub fn fts5_prefixed_token(word: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(word.len() + 1);
    out.push(FTS_TERM_PREFIX);
    for i in 0..word.len() as u64 {
        out.push(word.as_bytes()[i as usize]);
    }
    out
}

pub fn assert_fts5_token_eq(tok: &[u8], want: &str) {
    if tok.is_empty() {
        panic!(
            "{}",
            Str::from(format!("expected prefixed token '{want}', got empty"))
        );
        return;
    }
    assert!(
        tok[0] == FTS_TERM_PREFIX,
        "{}",
        Str::from(format!(
            "token prefix for '{want}': got {}, want {FTS_TERM_PREFIX}",
            tok[0]
        ))
    );
    match bytes_to_str(&tok[1..tok.len()]) {
        Ok(got) => assert!(
            got == *want,
            "{}",
            Str::from(format!("token mismatch: got '{got}', want '{want}'"))
        ),
        Err(_) => panic!(
            "{}",
            Str::from(format!("token for '{want}' is not valid UTF-8"))
        ),
    }
}

pub fn assert_fts5_error(db: &mut Database, sql: &str, want: Fts5ErrorKind) {
    match db.exec(sql) {
        Ok(_) => panic!("{}", Str::from(format!("expected {want:?}, got Ok: {sql}"))),
        Err(err) => assert!(
            want.matches(err),
            "{}",
            Str::from(format!("expected {want:?}, got {err:?}: {sql}"))
        ),
    }
}

pub fn assert_fts5_error_cases(db: &mut Database, cases: &[(Str, Fts5ErrorKind)]) {
    for (sql, want) in cases.iter() {
        assert_fts5_error(db, sql, *want);
    }
}

pub fn assert_fts5_trigger_error(
    db: &mut Database,
    name: &str,
    create_sql: &str,
    fire_sql: &str,
    want: Fts5ErrorKind,
) -> Result<(), Error> {
    fts_t_exec(db, create_sql)?;
    assert_fts5_error(db, fire_sql, want);
    fts_t_exec(db, &Str::from(format!("DROP TRIGGER {name}")))
}

pub fn assert_fts5_prepare_unsupported(db: &mut Database, sql: &str) -> Result<(), Error> {
    match db.prepare(sql) {
        Ok(st) => {
            checked_finish(st, db)?;
            panic!(
                "{}",
                Str::from(format!("expected Unsupported prepare, got Ok: {sql}"))
            )
        }
        Err(err) => {
            assert!(
                matches!(err, Error::Unsupported),
                "{}",
                Str::from(format!("expected Unsupported, got {err:?}: {sql}"))
            );
            Ok(())
        }
    }
}

pub fn assert_fts5_open_writer_error(path: &str, dir: &str, want: Fts5ErrorKind) {
    match Database::open_writer(path, dir) {
        Ok(w) => {
            Database::close(w);
            panic!(
                "{}",
                Str::from(format!("expected {want:?} opening {path}, got Ok"))
            )
        }
        Err(err) => assert!(
            want.matches(err),
            "{}",
            Str::from(format!("expected {want:?} opening {path}, got {err:?}"))
        ),
    }
}

pub fn assert_fts5_rows_eq(label: &str, got: &[i64], want: &[i64]) {
    if fts_t_rows_eq(got, want) {
        return;
    }
    let limit = (got.len() as u64).min(want.len() as u64);
    for i in 0..limit {
        if got[i as usize] != want[i as usize] {
            panic!(
                "{}",
                Str::from(format!(
                    "{label}: got len {}, want len {}, first mismatch at {i}: got {}, want {}",
                    got.len() as u64,
                    want.len() as u64,
                    got[i as usize],
                    want[i as usize]
                ))
            );
            return;
        }
    }
    let detail = if got.len() > want.len() {
        Str::from(format!("extra got {}", got[limit as usize]))
    } else {
        Str::from(format!("missing want {}", want[limit as usize]))
    };
    panic!(
        "{}",
        Str::from(format!(
            "{label}: got len {}, want len {}, {detail} at {limit}",
            got.len() as u64,
            want.len() as u64
        ))
    )
}

pub fn assert_fts5_ids(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
    want: &[i64],
) -> Result<(), Error> {
    let got = fts_t_ids(db, sql, params)?;
    assert_fts5_rows_eq(&Str::from(format!("rowid mismatch for {sql}")), &got, want);
    Ok(())
}

pub fn assert_fts5_match_ids(
    db: &mut Database,
    sql: &str,
    query: &str,
    want: &[i64],
) -> Result<(), Error> {
    let got = fts_t_ids(db, sql, &[OwnedVal::text(query)])?;
    assert_fts5_rows_eq(&Str::from(format!("MATCH '{query}' mismatch")), &got, want);
    Ok(())
}

pub fn assert_fts5_cells(db: &mut Database, cases: &[(Str, u32, Str)]) -> Result<(), Error> {
    for (sql, col, want) in cases.iter() {
        let got = fts_t_str_at(db, sql, 0, *col)?;
        assert!(
            got == *want,
            "{}",
            Str::from(format!(
                "cell mismatch for {sql}: got '{got}', want '{want}'"
            ))
        );
    }
    Ok(())
}

pub fn assert_fts5_tag_counts(
    db: &mut Database,
    table: &str,
    cases: &[(Str, u64)],
) -> Result<(), Error> {
    for (tag, want) in cases.iter() {
        let got = fts5_row_count(
            db,
            &Str::from(format!("SELECT tag FROM {table} WHERE tag = '{tag}'")),
        )?;
        assert!(
            got == *want,
            "{}",
            Str::from(format!("{table} tag '{tag}': got {got}, want {want}"))
        );
    }
    Ok(())
}

pub fn assert_fts5_shadow_stats(
    db: &mut Database,
    table: &str,
    want: &Fts5ShadowStats,
) -> Result<(), Error> {
    let got = fts5_read_shadow_stats(db, table)?;
    assert_eq!(&*got.avg_hex, &*want.avg_hex);
    assert_eq!(got.seg_count, want.seg_count);
    assert_eq!(got.doc_count, want.doc_count);
    Ok(())
}

pub fn assert_fts5_step_ints(
    st: &mut Statement,
    db: &mut Database,
    want: &[i64],
) -> Result<(), Error> {
    for &expected in want.iter() {
        assert!(st.step(db)? == StepResult::Row);
        let OwnedVal::Int(got) = st.column(0)? else {
            panic!("{}", "expected Int column, got non-Int");
            return Ok(());
        };
        assert_eq!(*got, expected);
    }
    assert!(st.step(db)? == StepResult::Done);
    Ok(())
}

pub fn assert_fts5_stock_eq(path: &str, sql: &str, want: &str) -> Result<(), Error> {
    let got = b8_stock(path, sql)?;
    let got = got.trim();
    assert!(
        got == want,
        "{}",
        Str::from(format!("stock sqlite3 '{sql}': got '{got}', want '{want}'"))
    );
    Ok(())
}

pub fn assert_fts5_tokens(tokenizer: FtsTokenizer, input: &str, want: &[Str]) -> Result<(), Error> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut retained: u64 = 0;
    fts_tokenize_with(tokenizer, input.as_bytes(), &mut out, &mut retained)?;
    assert!(
        out.len() == want.len(),
        "{}",
        Str::from(format!(
            "token count for '{input}': got {}, want {}",
            out.len() as u64,
            want.len() as u64
        ))
    );
    for i in 0..want.len() as u64 {
        assert_fts5_token_eq(&out[i as usize], &want[i as usize]);
    }
    Ok(())
}

pub fn assert_fts5_outer_scope_case(
    pager: &mut Pager,
    sql: &str,
    schema: &Schema,
    outer: &OuterScope,
    retained: u64,
    outcome: Fts5Outcome,
) -> Result<(), Error> {
    let mut q = parse_read(sql.as_bytes(), &[], None)?;
    q.outer = Some(outer.clone());
    let mut env = Scope {
        tables: Vec::new(),
        retained,
        statements: 0,
        params: &[],
        outer: Some(outer.clone()),
        hash_key: schema.hash_key,
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        pass: ReadPass::Direct,
        describe_only: false,
        no_values_merge: false,
        no_cte_cache: false,
        cte_cache_floor: 0,
        temp_desc: Vec::new(),
        outer_extra: Vec::new(),
        used_outer: false,
        used_nondet: false,
        spec_work: 0,
        total_spec_work: 0,
        correlated_execs: 0,
        min_non_trig_depth: u32::MAX,
        min_outer_depth: u32::MAX,
        outer_refs: Vec::new(),
        fragments: Vec::new(),
        tracking: false,
        resolved: Vec::new(),
        fts_plans: Vec::new(),
    };
    let mut rel = relation();
    let mut out = Output::memory();
    let res = run_query(
        pager,
        &mut q,
        schema,
        &mut env,
        Run {
            destination: Destination::Typed,
            depth: 1,
            header: false,
            pull: false,
            exists_only: false,
            key_proj: KeyProj::None,
            trusted_indexes: false,
        },
        &mut rel,
        &mut out,
    );
    match outcome {
        Fts5Outcome::Fits => assert!(
            matches!(res, Ok(_)),
            "{}",
            Str::from(format!("expected Ok for {sql}"))
        ),
        Fts5Outcome::OverLimit => assert!(
            matches!(res, Err(Error::ResourceLimit)),
            "{}",
            Str::from(format!("expected ResourceLimit for {sql}"))
        ),
    }
    assert_eq!(env.retained, retained);
    Ok(())
}

// Zero-allocation wrappers (called exclusively from the dedicated budget test)
pub fn budget_fts_is_diacritic(cp: u32) -> bool {
    let _budget = AllocBudget::new(0);
    fts_is_diacritic(cp)
}

pub fn budget_fts_is_sep(cp: u32) -> bool {
    let _budget = AllocBudget::new(0);
    fts_is_sep(cp)
}

pub fn budget_fts_decode_utf8(b: &[u8], at: u64) -> (u32, u64) {
    let _budget = AllocBudget::new(0);
    fts_decode_utf8(b, at)
}

pub fn budget_fts_fold_cp_mode(cp: u32, mode: u8) -> u32 {
    let _budget = AllocBudget::new(0);
    fts_fold_cp_mode(cp, mode)
}

pub fn budget_fts_porter_stem(tok: &mut Vec<u8>) {
    let _budget = AllocBudget::new(0);
    fts_porter_stem(tok);
}

pub fn budget_fts_tomb_page_shape(page: &[u8]) -> Result<(u64, u64), Error> {
    let _budget = AllocBudget::new(0);
    fts_tomb_page_shape(page)
}

pub fn budget_fts_tomb_page_has(page: &[u8], n_pg: u64, key: u64) -> Result<bool, Error> {
    let _budget = AllocBudget::new(0);
    fts_tomb_page_has(page, n_pg, key)
}

pub fn budget_fts_varint_end(pv: &[u8], pi: u64) -> u64 {
    let _budget = AllocBudget::new(0);
    fts_varint_end(pv, pi)
}

pub fn budget_fts_is_q_bare(c: u8) -> bool {
    let _budget = AllocBudget::new(0);
    fts_is_q_bare(c)
}

pub fn budget_fts_has_i64(sorted: &[i64], target: i64) -> bool {
    let _budget = AllocBudget::new(0);
    fts_has_i64(sorted, target)
}

// Independent reference oracles for seeded property tests
pub fn ref_fts5_varint_len(v: u64) -> u64 {
    if v < (1 << 7) {
        return 1;
    }
    if v < (1 << 14) {
        return 2;
    }
    if v < (1 << 21) {
        return 3;
    }
    if v < (1 << 28) {
        return 4;
    }
    if v < (1 << 35) {
        return 5;
    }
    if v < (1 << 42) {
        return 6;
    }
    if v < (1 << 49) {
        return 7;
    }
    if v < (1 << 56) {
        return 8;
    }
    9
}

pub fn ref_fts5_tokenize(indices: &[u64], mode: u8) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    let mut cur = Str::new();
    for &idx in indices.iter() {
        let atom = &(*FTS5_ATOMS)[idx as usize];
        match atom.kind {
            Fts5AtomKind::TokenChar => cur.push_str(&atom.folded[mode as u64 as usize]),
            Fts5AtomKind::Separator => {
                if !cur.is_empty() {
                    out.push(cur);
                    cur = Str::new();
                }
            }
            Fts5AtomKind::Diacritic => {
                if mode == 0 && !cur.is_empty() {
                    cur.push_str(&atom.folded[0]);
                }
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn ref_fts5_porter_measure(buf: [u8; 64], n: u64) -> u64 {
    let mut prev_cons = false;
    let mut in_vowel = false;
    let mut measure: u64 = 0;
    for i in 0..n {
        let c = buf[i as usize];
        let is_vowel = c == b'a'
            || c == b'e'
            || c == b'i'
            || c == b'o'
            || c == b'u'
            || (prev_cons && c == b'y');
        if in_vowel && !is_vowel {
            measure += 1;
        }
        in_vowel = is_vowel;
        prev_cons = !is_vowel;
    }
    measure
}

pub fn ref_fts5_column_has_phrase(words: &[Str], phrase: &[Str], kind: Fts5MatchKind) -> bool {
    if phrase.is_empty() || words.len() < phrase.len() {
        return false;
    }
    let limit = words.len() as u64 - phrase.len() as u64;
    for start in 0..=limit {
        let mut matched = true;
        for k in 0..phrase.len() as u64 {
            let is_last = k + 1 == phrase.len() as u64;
            let ok = if is_last && matches!(kind, Fts5MatchKind::Prefix) {
                words[(start + k) as usize].starts_with(&*phrase[k as usize])
            } else {
                words[(start + k) as usize] == phrase[k as usize]
            };
            if !ok {
                matched = false;
                break;
            }
        }
        if matched {
            return true;
        }
    }
    false
}

pub fn ref_fts5_doc_matches(
    doc: &Fts5RefDoc,
    phrase: &[Str],
    kind: Fts5MatchKind,
    scope: Fts5ColumnScope,
) -> bool {
    if ref_fts5_column_has_phrase(&doc.col_a, phrase, kind) {
        return true;
    }
    match scope {
        Fts5ColumnScope::All => ref_fts5_column_has_phrase(&doc.col_b, phrase, kind),
        Fts5ColumnScope::First => false,
    }
}

pub fn ref_fts5_match_ids(
    docs: &[Fts5RefDoc],
    phrase: &[Str],
    kind: Fts5MatchKind,
    scope: Fts5ColumnScope,
) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    for doc in docs.iter() {
        if ref_fts5_doc_matches(doc, phrase, kind, scope) {
            out.push(doc.id);
        }
    }
    out.sort();
    out
}

pub fn ref_fts5_match_both_ids(docs: &[Fts5RefDoc], first: &str, second: &str) -> Vec<i64> {
    let p1 = [first.to_text()];
    let p2 = [second.to_text()];
    let mut out: Vec<i64> = Vec::new();
    for doc in docs.iter() {
        if ref_fts5_doc_matches(doc, &p1, Fts5MatchKind::Exact, Fts5ColumnScope::All)
            && ref_fts5_doc_matches(doc, &p2, Fts5MatchKind::Exact, Fts5ColumnScope::All)
        {
            out.push(doc.id);
        }
    }
    out.sort();
    out
}

pub fn ref_fts5_all_ids(docs: &[Fts5RefDoc]) -> Vec<i64> {
    let mut out = docs.iter().map(|doc| doc.id).collect::<Vec<_>>();
    out.sort();
    out
}

// Seeded generators
pub fn fts5_pick_words(t: &mut Tape, min_len: u64, max_len: u64) -> (Vec<Str>, Str) {
    let count = t.uint_span(min_len, max_len);
    let mut words = Vec::with_capacity(count as usize);
    let mut text = Str::new();
    for i in 0..count {
        let word = &(*FTS5_VOCAB)[t.pick((*FTS5_VOCAB).len() as u64) as usize];
        if i > 0 {
            text.push_str(" ");
        }
        text.push_str(word);
        words.push(word.to_text());
    }
    (words, text)
}

// Pure unit and format-contract tests
#[test]
fn fts5_pure_helpers_run_within_zero_allocation_budget() -> TestResult {
    assert!(budget_fts_is_diacritic(0x300));
    assert!(budget_fts_is_diacritic(0x331));
    assert!(!budget_fts_is_diacritic(0x305));
    assert!(!budget_fts_is_diacritic(0x332));
    assert!(budget_fts_is_sep(b'_' as u32));
    assert!(budget_fts_is_sep(b' ' as u32));
    assert!(!budget_fts_is_sep(b'a' as u32));
    assert!(!budget_fts_is_sep(b'9' as u32));
    assert!(budget_fts_is_sep(0x00a0));
    let (cp_e, next_e) = budget_fts_decode_utf8(b"\xc3\xa9x", 0);
    assert_eq!(cp_e, 0x00e9);
    assert_eq!(next_e, 2);
    let (cp_bad, next_bad) = budget_fts_decode_utf8(b"\xc0\x80", 0);
    assert_eq!(cp_bad, 0xfffd);
    assert_eq!(next_bad, 2);
    assert_eq!(budget_fts_fold_cp_mode(b'A' as u32, 1), b'a' as u32);
    assert_eq!(budget_fts_fold_cp_mode(0x00c9, 0), 0x00e9);
    assert_eq!(budget_fts_fold_cp_mode(0x00c9, 1), b'e' as u32);
    assert_eq!(budget_fts_fold_cp_mode(0x01d6, 1), 0x01d6);
    assert_eq!(budget_fts_fold_cp_mode(0x01d6, 2), b'u' as u32);
    let mut tok = fts5_prefixed_token("relational");
    budget_fts_porter_stem(&mut tok);
    assert!(&tok == b"0relat");
    let mut page = fts5_new_tomb_page(FTS_TOMB_MINSLOT, 4);
    assert_eq!(fts_tomb_add_to_page(&mut page, false, 1, 42)?, 0);
    let (sz_key, n_slot) = budget_fts_tomb_page_shape(&page)?;
    assert_eq!(sz_key, 4);
    assert_eq!(n_slot, FTS_TOMB_MINSLOT);
    assert!(budget_fts_tomb_page_has(&page, 1, 42)?);
    assert!(!budget_fts_tomb_page_has(&page, 1, 43)?);
    assert_eq!(budget_fts_varint_end(b"\x7f\x01", 0), 1);
    assert_eq!(budget_fts_varint_end(b"\x81\x02\x03", 0), 2);
    assert_eq!(
        budget_fts_varint_end(b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\x00", 0),
        9
    );
    assert_eq!(budget_fts_varint_end(b"\x81\x82", 0), 2);
    assert!(budget_fts_is_q_bare(b'a'));
    assert!(budget_fts_is_q_bare(b'_'));
    assert!(budget_fts_is_q_bare(0x80));
    assert!(!budget_fts_is_q_bare(b'*'));
    assert!(!budget_fts_is_q_bare(b':'));
    let sorted = [i64::MIN, -1, 0, i64::MAX];
    assert!(budget_fts_has_i64(&sorted, i64::MIN));
    assert!(budget_fts_has_i64(&sorted, i64::MAX));
    assert!(!budget_fts_has_i64(&sorted, 1));
    Ok(())
}

#[test]
fn fts5_tombstone_page_shape_format_constants_and_pure_helpers() -> TestResult {
    // Documented SQLite FTS5 v4 on-disk format and tokenizer boundaries.
    assert_eq!(FTS_VERSION, 4);
    assert_eq!(FTS_MIN_PGSZ, 32);
    assert_eq!(FTS_DEFAULT_PGSZ, 4050);
    assert_eq!(FTS_MAX_PGSZ, 65_500);
    assert_eq!(FTS_TERM_PREFIX, 0x30);
    assert_eq!(FTS_AVG_ROWID, 1);
    assert_eq!(FTS_STRUCT_ROWID, 10);
    assert_eq!(FTS_MAX_TOKEN_BYTES, 32_768);
    assert_eq!(FTS_PORTER_MAX_TOKEN, 64);
    assert_eq!(FTS_TOMB_MINSLOT, 32);
    assert_eq!(fts_tomb_rowid(0, 0), FTS5_TOMB_ROWID_BASE);
    assert_eq!(fts_tomb_rowid(1, 7), FTS5_TOMB_ROWID_BASE + (1 << 37) + 7);
    // Completely full 32-slot tombstone page fails Corrupt on both probe and insert.
    let mut full_pg = fts5_new_tomb_page(FTS_TOMB_MINSLOT, 4);
    store_u32_be(&mut full_pg, 4, 1);
    for fi in 0..FTS_TOMB_MINSLOT {
        store_u32_be(
            &mut full_pg,
            FTS5_TOMB_HEADER_BYTES + fi * 4,
            (fi + 1) as u32,
        );
    }
    assert!(matches!(
        fts_tomb_page_has(&full_pg, 1, 33),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        fts_tomb_add_to_page(&mut full_pg, false, 1, 33),
        Err(Error::Corrupt)
    ));
    // Reject short headers, unknown sz_key, empty body, and unaligned lengths.
    for &(len, sz_key) in FTS5_TOMB_BAD_SHAPES.iter() {
        let mut bad_pg = vec![0; len as usize];
        bad_pg[0] = sz_key;
        assert!(matches!(fts_tomb_page_shape(&bad_pg), Err(Error::Corrupt)));
    }
    let p12 = fts5_new_tomb_page(1, 4);
    let (k12, n12) = fts_tomb_page_shape(&p12)?;
    assert_eq!(k12, 4);
    assert_eq!(n12, 1);
    let p16_8 = fts5_new_tomb_page(1, 8);
    let (k16_8, n16_8) = fts_tomb_page_shape(&p16_8)?;
    assert_eq!(k16_8, 8);
    assert_eq!(n16_8, 1);
    // Synthetic 16-byte 4-byte-key page intentionally exposes both slots (real writers emit >= 32 slots).
    let mut p16_4 = fts5_new_tomb_page(2, 4);
    let (k16_4, n16_4) = fts_tomb_page_shape(&p16_4)?;
    assert_eq!(k16_4, 4);
    assert_eq!(n16_4, 2);
    store_u32_be(&mut p16_4, 12, 3);
    assert!(fts_tomb_page_has(&p16_4, 1, 3)?);
    assert!(!fts_tomb_page_has(&p16_4, 1, 2)?);
    // Round-trip an 8-byte big-endian key and confirm 4-byte page rejects keys > u32.MAX.
    let mut pg8 = fts5_new_tomb_page(FTS_TOMB_MINSLOT, 8);
    let wide_key: u64 = 0x0102_0304_0506_0708;
    assert_eq!(fts_tomb_add_to_page(&mut pg8, false, 1, wide_key)?, 0);
    assert!(fts_tomb_page_has(&pg8, 1, wide_key)?);
    assert_eq!(be32(&pg8, 4)?, 1);
    let mut pg4 = fts5_new_tomb_page(FTS_TOMB_MINSLOT, 4);
    assert_eq!(
        fts_tomb_add_to_page(&mut pg4, false, 1, u32::MAX as u64 + 1)?,
        2
    );
    // Pure segment, lexer, and query helpers.
    assert_eq!(fts_lcp(b"0alpha", b"0alpine"), 4);
    assert_eq!(fts_lcp(b"0a", b"0b"), 1);
    assert_eq!(fts_lcp(b"", b"0a"), 0);
    assert_eq!(fts_flip_cmp(CMP_LT), CMP_GT);
    assert_eq!(fts_flip_cmp(CMP_LE), CMP_GE);
    assert_eq!(fts_flip_cmp(CMP_GT), CMP_LT);
    assert_eq!(fts_flip_cmp(CMP_GE), CMP_LE);
    assert_eq!(fts_flip_cmp(CMP_EQ), CMP_EQ);
    assert_eq!(fts_flip_cmp(CMP_NE), CMP_NE);
    assert!(fts_is_q_space(b' '));
    assert!(fts_is_q_space(b'\t'));
    assert!(fts_is_q_space(11));
    assert!(fts_is_q_space(12));
    assert!(!fts_is_q_space(b'a'));
    assert!(fts_is_magic_rowid("ROWID"));
    assert!(fts_is_magic_rowid("_rowid_"));
    assert!(fts_is_magic_rowid("oid"));
    assert!(!fts_is_magic_rowid("id"));
    assert!(fts_has_pos(&[0, 5, 12], 5));
    assert!(!fts_has_pos(&[0, 5, 12], 6));
    assert_fts5_rows_eq(
        "fts_intersect_ids",
        &fts_intersect_ids(&[-5, 0, 2, 9], &[-1, 0, 9, 10]),
        &[0, 9],
    );
    // Prefix-compressed leaf term header decoding and bounds rejection.
    let leaf = FtsLeafPage {
        bytes: vec![0, 0, 0, 0, 3, b'0', b'a', b'b', 99, 2, 2, b'c', b'd', 88],
        roff: 0,
        sz: 14,
        offs: vec![4, 9],
    };
    let mut cur: Vec<u8> = Vec::new();
    let (d0, e0) = fts_decode_term_hdr(&leaf, 0, &mut cur)?;
    assert_eq!(d0, 8);
    assert_eq!(e0, 9);
    assert_fts5_token_eq(&cur, "ab");
    let (d1, e1) = fts_decode_term_hdr(&leaf, 1, &mut cur)?;
    assert_eq!(d1, 13);
    assert_eq!(e1, 14);
    assert_fts5_token_eq(&cur, "acd");
    let bad_leaf = FtsLeafPage {
        bytes: vec![0, 0, 0, 0, 9, b'0'],
        roff: 0,
        sz: 6,
        offs: vec![4],
    };
    assert!(matches!(
        fts_decode_term_hdr(&bad_leaf, 0, &mut cur),
        Err(Error::Corrupt)
    ));
    // Structural poslist errors (zero sentinel, dangling column marker, out-of-range col/pos)
    // fail Corrupt; incomplete varints propagate Truncated.
    let mut sink: Vec<u64> = Vec::new();
    let mut ret: u64 = 0;
    assert!(matches!(
        fts_decode_poslist(b"\x00", None, true, &mut ret, &mut sink),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        fts_decode_poslist(b"\x01", None, true, &mut ret, &mut sink),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        fts_decode_poslist(b"\x80", None, true, &mut ret, &mut sink),
        Err(Error::Truncated)
    ));
    let mut bad_col: Vec<u8> = Vec::new();
    push_varint(&mut bad_col, 1);
    push_varint(&mut bad_col, u32::MAX as u64 + 1);
    assert!(matches!(
        fts_decode_poslist(&bad_col, None, true, &mut ret, &mut sink),
        Err(Error::Corrupt)
    ));
    let mut bad_pos: Vec<u8> = Vec::new();
    push_varint(&mut bad_pos, u32::MAX as u64 + 2);
    push_varint(&mut bad_pos, 3);
    assert!(matches!(
        fts_decode_poslist(&bad_pos, None, true, &mut ret, &mut sink),
        Err(Error::Corrupt)
    ));
    // Fixed unsupported, malformed, and NEAR* MATCH parser cases.
    let tokenizer = FtsTokenizer {
        porter: false,
        remove_diacritics: 1,
    };
    for bad in (*FTS5_UNSUPPORTED_MATCH_QUERIES).iter() {
        let mut q_ret: u64 = 0;
        assert!(matches!(
            fts_parse_match(tokenizer, bad.as_bytes(), &mut q_ret),
            Err(Error::Unsupported)
        ));
    }
    for bad in (*FTS5_MALFORMED_MATCH_QUERIES).iter() {
        let mut q_ret: u64 = 0;
        assert!(matches!(
            fts_parse_match(tokenizer, bad.as_bytes(), &mut q_ret),
            Err(Error::Sql(_))
        ));
    }
    // NEAR* carries a prefix marker, so it parses as an ordinary prefix term rather than NEAR().
    let mut near_ret: u64 = 0;
    let (near_phrases, near_empty) = fts_parse_match(tokenizer, b"NEAR*", &mut near_ret)?;
    assert!(!near_empty);
    assert_eq!(near_phrases.len() as u64, 1);
    assert!(near_phrases[0].prefix);
    assert_eq!(near_phrases[0].tokens.len() as u64, 1);
    assert_fts5_token_eq(&near_phrases[0].tokens[0], "near");
    Ok(())
}

#[test]
fn fts5_fts_guard_missing_skips_out_of_bounds_table_ids() -> TestResult {
    let mut r0 = relation();
    r0.cols.push(ColSpec {
        name: "rowid".into(),
        decl: "INTEGER".into(),
        affinity: Affinity::Integer,
        coll: Collation::Binary,
        pk: true,
        integer_pk: true,
        slot: -1,
        dflt: Dflt::None,
        generated_virtual: false,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        not_null: false,
        dflt_text: None,
        generated: false,
        generated_expr: Str::new(),
        autoincrement: false,
        is_json_tvf_val: false,
    });
    r0.cols.push(ColSpec {
        name: "body".into(),
        decl: "TEXT".into(),
        affinity: Affinity::Text,
        coll: Collation::Binary,
        pk: false,
        integer_pk: false,
        slot: 0,
        dflt: Dflt::None,
        generated_virtual: false,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        not_null: false,
        dflt_text: None,
        generated: false,
        generated_expr: Str::new(),
        autoincrement: false,
        is_json_tvf_val: false,
    });
    r0.fts_missing.push(42);
    let tables: Vec<Relation> = vec![r0];
    let mut q_oob = empty_query();
    q_oob.exprs.push(ExprNode {
        kind: ExprKind::Col(1),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    q_oob.facts.push(ExprFacts {
        aff: Affinity::None,
        declared: None,
        explicit: None,
        ep_collate: false,
        depth: 1,
        aggregate: false,
        window: false,
        need: 0,
    });
    fts_guard_missing(&mut q_oob, &tables, &[99])?;
    assert!(matches!(q_oob.exprs[0].kind, ExprKind::Col(1)));
    let mut q = empty_query();
    q.exprs.push(ExprNode {
        kind: ExprKind::Col(1),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    q.facts.push(ExprFacts {
        aff: Affinity::None,
        declared: None,
        explicit: None,
        ep_collate: false,
        depth: 1,
        aggregate: false,
        window: false,
        need: 0,
    });
    fts_guard_missing(&mut q, &tables, &[99, 0, 1])?;
    let ExprKind::Call(call) = q.exprs[0].kind else {
        panic!("{}", "expected guarded Call node");
        return Ok(());
    };
    assert!(matches!(call.func, Scalar::Core(CoreFn::FtsCheck)));
    Ok(())
}

#[test]
fn fts5_porter_stemmer_and_unicode61_remove_diacritics_0_1_2_parity() -> TestResult {
    let porter_rd2 = FtsTokenizer {
        porter: true,
        remove_diacritics: 2,
    };
    for (input, want) in (*FTS5_PORTER_VECTORS).iter() {
        assert_fts5_tokens(porter_rd2, input, &[want.to_text()])?;
    }
    for (input, want) in (*FTS5_PORTER_STEP1A_CASES).iter() {
        let mut buf = [0; 64];
        for i in 0..input.len() as u64 {
            buf[i as usize] = input.as_bytes()[i as usize];
        }
        let got_len = fts_porter_step1a(buf, input.len() as u64);
        assert!(
            got_len == want.len() as u64,
            "{}",
            Str::from(format!(
                "step1a '{input}': got len {got_len}, want '{want}'"
            ))
        );
        assert!(&input[..got_len as usize] == want);
    }
    let rd0 = FtsTokenizer {
        remove_diacritics: 0,
        porter: false,
    };
    assert_fts5_tokens(
        rd0,
        "Café NAÏVE ǖ É",
        &[
            Str::lit("café"),
            Str::lit("naïve"),
            Str::lit("ǖ"),
            Str::lit("é"),
        ],
    )?;
    assert_fts5_tokens(
        FtsTokenizer {
            remove_diacritics: 1,
            porter: false,
        },
        "Café ǖ",
        &[Str::lit("cafe"), Str::lit("ǖ")],
    )?;
    // remove_diacritics 0 drops leading and standalone combining marks while keeping mid-token ones.
    assert_fts5_tokens(rd0, "\u{0300}\u{0301}", &[])?;
    assert_fts5_tokens(
        rd0,
        "\u{0300}a \u{0301}bc",
        &[Str::lit("a"), Str::lit("bc")],
    )?;
    assert_fts5_tokens(rd0, "a\u{0300}b", &[Str::lit("a\u{0300}b")])?;
    Ok(())
}

// Seeded property tests (pure)
#[test]
fn seeded_fts5_varint_boundaries_and_poslist_decoding_match_reference() -> TestResult {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for trial in 0u64..32 {
            let v = if trial < FTS5_VARINT_BOUNDARIES.len() as u64 {
                FTS5_VARINT_BOUNDARIES[trial as usize]
            } else if trial == FTS5_VARINT_BOUNDARIES.len() as u64 {
                0
            } else {
                let bits = t.uint_span(1, 63);
                t.uint_span(0, (1 << bits) - 1)
            };
            let (buf, n) = encode_varint(v);
            let want_len = ref_fts5_varint_len(v);
            assert!(
                n == want_len,
                "{}",
                Str::from(format!("varint len for {v}: got {n}, want {want_len}"))
            );
            let mut encoded = Vec::with_capacity((n + 2) as usize);
            encoded.push(0x55);
            for i in 0..n {
                encoded.push(buf[i as usize]);
            }
            encoded.push(0x7f);
            let (decoded, next) = varint(&encoded, 1)?;
            assert_eq!(decoded, v);
            assert_eq!(next, 1 + n);
            assert_eq!(fts_varint_end(&encoded, 1), 1 + n);
            if n > 1 {
                let trunc = &(&encoded)[1..n as usize];
                assert_eq!(fts_varint_end(trunc, 0), n - 1);
                assert!(matches!(varint(trunc, 0), Err(Error::Truncated)));
            }
            // Build a valid sorted multi-column poslist (strictly increasing column IDs with 0
            // allowed only first, and strictly increasing positions within each column).
            // Force non-empty shapes on opening trials; place the empty poslist after them.
            let n_cols = if trial < 4 {
                trial + 1
            } else if trial == 4 {
                0
            } else {
                t.uint_span(1, 4)
            };
            let mut raw: Vec<u8> = Vec::new();
            let col_filter = if trial % 3 == 0 {
                None
            } else {
                Some(t.uint_span(0, 8) as u32)
            };
            let mut want_filtered: Vec<u64> = Vec::new();
            let mut next_col: u64 = 0;
            for ci in 0..n_cols {
                let col = if ci == 0 {
                    if trial == 0 {
                        1
                    } else if trial == 1 || t.bool() {
                        0
                    } else {
                        t.uint_span(1, 2)
                    }
                } else {
                    next_col + t.uint_span(0, 1)
                };
                next_col = col + 1;
                if col != 0 {
                    push_varint(&mut raw, 1);
                    push_varint(&mut raw, col);
                }
                let hits = t.uint_span(1, 5);
                let mut pos: u64 = 0;
                for hi in 0..hits {
                    let delta = if hi == 0 {
                        if trial == 0 { 0 } else { t.uint_span(0, 300) }
                    } else {
                        t.uint_span(1, 300)
                    };
                    pos += delta;
                    push_varint(&mut raw, delta + 2);
                    let packed = (col << 32) | pos;
                    if matches!(col_filter, None) || col_filter == Some(col as u32) {
                        want_filtered.push(packed);
                    }
                }
            }
            let mut got: Vec<u64> = Vec::new();
            let mut retained: u64 = 0;
            let matched = fts_decode_poslist(&raw, col_filter, true, &mut retained, &mut got)?;
            assert!(matched == !want_filtered.is_empty());
            assert_eq!(got.len() as u64, want_filtered.len() as u64);
            for i in 0..got.len() as u64 {
                assert_eq!(got[i as usize], want_filtered[i as usize]);
            }
            assert_eq!(retained, want_filtered.len() as u64 * 8);
            let mut probe_out: Vec<u64> = Vec::new();
            let mut probe_ret: u64 = 0;
            let probed =
                fts_decode_poslist(&raw, col_filter, false, &mut probe_ret, &mut probe_out)?;
            assert!(probed == !want_filtered.is_empty());
            assert!(probe_out.is_empty());
            assert_eq!(probe_ret, 0);
        }
        Ok(())
    }
    (0..8).try_for_each(run)
}

#[test]
fn seeded_fts5_tombstone_page_insert_lookup_and_load_limit_match_reference() -> TestResult {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let shapes: [(u8, u64); 4] = [(4, 1), (8, 1), (4, 3), (8, 5)];
        for trial in 0u64..32 {
            let (sz_key, n_pg) = if trial < shapes.len() as u64 {
                shapes[trial as usize]
            } else {
                let k: u8 = if t.bool() { 4 } else { 8 };
                (k, t.uint_span(1, 7))
            };
            let mut page = fts5_new_tomb_page(FTS_TOMB_MINSLOT, sz_key);
            let mut model: Vec<u64> = Vec::new();
            let mut has_zero = false;
            let ops = if trial == shapes.len() as u64 {
                0
            } else {
                t.uint_span(12, 24)
            };
            for step in 0..ops {
                let key = if step < FTS5_EDGE_ROWIDS.len() as u64 && trial < shapes.len() as u64 {
                    FTS5_EDGE_ROWIDS[step as usize] as u64
                } else if t.pick(4) == 0 {
                    FTS5_EDGE_ROWIDS[t.pick(FTS5_EDGE_ROWIDS.len() as u64) as usize] as u64
                } else if sz_key == 4 {
                    t.uint_span(0, 80)
                } else {
                    t.uint_span(0, 80) + (if t.bool() { 0 } else { u32::MAX as u64 + 1 })
                };
                let force = step >= 18 && model.len() as u64 + 1 < FTS_TOMB_MINSLOT;
                let rc = fts_tomb_add_to_page(&mut page, force, n_pg, key)?;
                if sz_key == 4 && key > u32::MAX as u64 {
                    assert_eq!(rc, 2);
                } else if key == 0 {
                    assert_eq!(rc, 0);
                    has_zero = true;
                } else if model.contains(&key) {
                    assert_eq!(rc, 0);
                } else if !force && model.len() as u64 >= FTS_TOMB_MINSLOT / 2 {
                    assert_eq!(rc, 1);
                } else {
                    assert_eq!(rc, 0);
                    model.push(key);
                }
            }
            assert_eq!(be32(&page, 4)? as u64, model.len() as u64);
            assert!(fts_tomb_page_has(&page, n_pg, 0)? == has_zero);
            for &key in model.iter() {
                assert!(fts_tomb_page_has(&page, n_pg, key)?);
            }
            for _ in 0u64..8 {
                let probe = t.uint_span(1, 120);
                assert!(fts_tomb_page_has(&page, n_pg, probe)? == model.contains(&probe));
            }
        }
        Ok(())
    }
    (0..8).try_for_each(run)
}

#[test]
fn seeded_fts5_unicode61_tokenizer_and_diacritic_modes_match_reference() -> TestResult {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for trial in 0u64..32 {
            let mode = if trial < 3 {
                trial as u8
            } else {
                t.pick(3) as u8
            };
            let mut indices: Vec<u64> = Vec::new();
            if trial < 3 {
                // Force leading mark, precomposed simple/compound letters, mid-token mark, and separator.
                indices = vec![11, 4, 12, 6, 8, 13, 0, 7, 9, 1, 2];
            } else if trial == 3 {
                // Empty input placed after the three forced mode trials.
            } else if trial == 4 {
                indices = vec![8, 11, 9, 12, 10, 13];
            } else {
                let len = t.uint_span(1, 24);
                for _ in 0..len {
                    indices.push(t.pick((*FTS5_ATOMS).len() as u64));
                }
            }
            let mut raw = Str::new();
            for &idx in indices.iter() {
                raw.push_str(&(*FTS5_ATOMS)[idx as usize].raw);
            }
            let want = ref_fts5_tokenize(&indices, mode);
            let tokenizer = FtsTokenizer {
                remove_diacritics: mode,
                porter: false,
            };
            let mut out: Vec<Vec<u8>> = Vec::new();
            let mut retained: u64 = 0;
            fts_tokenize_with(tokenizer, raw.as_bytes(), &mut out, &mut retained)?;
            assert!(
                out.len() == want.len(),
                "{}",
                Str::from(format!(
                    "mode {mode} len: got {}, want {}",
                    out.len() as u64,
                    want.len() as u64
                ))
            );
            let mut want_ret: u64 = 0;
            for i in 0..want.len() as u64 {
                assert_fts5_token_eq(&out[i as usize], &want[i as usize]);
                want_ret += 32 + out[i as usize].len() as u64;
            }
            assert_eq!(retained, want_ret);
            // Streaming fts_next_token yields the exact same token sequence and charge.
            let mut cursor: u64 = 0;
            let mut scratch: Vec<u8> = Vec::new();
            let mut stream_ret: u64 = 0;
            let mut seen: u64 = 0;
            while fts_next_token(
                tokenizer,
                raw.as_bytes(),
                &mut cursor,
                &mut scratch,
                &mut stream_ret,
            )? {
                assert!(seen < want.len() as u64);
                assert_fts5_token_eq(&scratch, &want[seen as usize]);
                seen += 1;
            }
            assert_eq!(seen, want.len() as u64);
            assert_eq!(stream_ret, want_ret);
        }
        Ok(())
    }
    (0..8).try_for_each(run)
}

#[test]
fn seeded_fts5_porter_stemmer_preserves_prefix_bounds_and_measure_invariants() -> TestResult {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let porter_tok = FtsTokenizer {
            porter: true,
            remove_diacritics: 1,
        };
        let suffix_count = (*FTS5_PORTER_SUFFIXES).len() as u64;
        let digits_trial = suffix_count + 2;
        for trial in 0u64..40 {
            let mut word = Str::new();
            if trial < suffix_count {
                let stem_len = t.uint_span(2, 8);
                for _ in 0..stem_len {
                    word.push(char::from((b'a' as u64 + t.pick(26)) as u8 & 127));
                }
                word.push_str(&(*FTS5_PORTER_SUFFIXES)[trial as usize]);
            } else if trial == suffix_count {
                word = Str::from(format!(
                    "{}es",
                    "x".repeat((FTS_PORTER_MAX_TOKEN - 2) as usize)
                ));
            } else if trial == suffix_count + 1 {
                word = Str::from(format!(
                    "{}es",
                    "x".repeat((FTS_PORTER_MAX_TOKEN - 1) as usize)
                ));
            } else if trial == digits_trial {
                word = Str::lit("0123456789");
            } else if trial == suffix_count + 3 {
                word = Str::lit("a");
            } else if trial == suffix_count + 4 {
                word = Str::lit("ab");
            } else {
                let len = t.uint_span(3, 20);
                for _ in 0..len {
                    word.push(char::from((b'a' as u64 + t.pick(26)) as u8 & 127));
                }
            }
            let mut tok = fts5_prefixed_token(&word);
            fts_porter_stem(&mut tok);
            assert!(!tok.is_empty());
            assert_eq!(tok[0], FTS_TERM_PREFIX);
            let stemmed = bytes_to_str(&tok[1..tok.len()])?;
            if word.len() <= 2 || word.len() as u64 > FTS_PORTER_MAX_TOKEN || trial == digits_trial
            {
                assert_eq!(&*stemmed, &*word);
            } else {
                assert!(!stemmed.is_empty());
                assert!(stemmed.len() <= word.len());
                for i in 0..stemmed.len() as u64 {
                    let b = stemmed.as_bytes()[i as usize];
                    assert!(b >= b'a');
                    assert!(b <= b'z');
                }
                let mut buf = [0; 64];
                for i in 0..word.len() as u64 {
                    buf[i as usize] = word.as_bytes()[i as usize];
                }
                let m = ref_fts5_porter_measure(buf, word.len() as u64);
                assert!(fts_porter_m_gt0(buf, word.len() as u64) == (m > 0));
                assert!(fts_porter_m_eq1(buf, word.len() as u64) == (m == 1));
                assert!(fts_porter_m_gt1(buf, word.len() as u64) == (m > 1));
                // Random ASCII casing folds to the exact same stem through fts_tokenize_with.
                let mut mixed = Str::new();
                for i in 0..word.len() as u64 {
                    let b = word.as_bytes()[i as usize];
                    let c = if t.bool() { b - 32 } else { b };
                    mixed.push(char::from(c & 127));
                }
                assert_fts5_tokens(porter_tok, &mixed, &[stemmed])?;
            }
            // Independent stem-plus-suffix step 1a rule check (stem ends outside s/i/e).
            let (suffix, drop_len) = &(*FTS5_PORTER_STEP1A_SUFFIXES)
                [(trial % (*FTS5_PORTER_STEP1A_SUFFIXES).len() as u64) as usize];
            let stem_len = t.uint_span(1, 8);
            let mut sbuf = [0; 64];
            for i in 0..stem_len - 1 {
                sbuf[i as usize] = (b'a' as u64 + t.pick(26)) as u8;
            }
            sbuf[(stem_len - 1) as usize] = FTS5_PORTER_STEP1A_STEM_TAILS.as_bytes()
                [t.pick(FTS5_PORTER_STEP1A_STEM_TAILS.len() as u64) as usize];
            for i in 0..suffix.len() as u64 {
                sbuf[(stem_len + i) as usize] = suffix.as_bytes()[i as usize];
            }
            let full_len = stem_len + suffix.len() as u64;
            assert_eq!(fts_porter_step1a(sbuf, full_len), full_len - *drop_len);
        }
        Ok(())
    }
    (0..8).try_for_each(run)
}

#[test]
fn seeded_fts5_match_query_parser_matches_reference_grammar() -> TestResult {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let tokenizer = FtsTokenizer {
            porter: false,
            remove_diacritics: 1,
        };
        // SQLite reduces each whitespace-separated group first (dropping empty-token phrases) and
        // intersects groups at explicit AND, so a query matches nothing iff any group has zero terms.
        // When n_groups > 1, each group stays either all-empty or all-non-empty because fts_parse_match
        // currently diverges from SQLite on mixed groups with an empty phrase adjacent to AND
        // (such as `alpha "" AND beta` and `alpha AND "" beta`), left for a separate production fix.
        for trial in 0u64..32 {
            let n_groups = if trial == 0 || trial == 1 || trial == 3 {
                1
            } else if trial == 2 || trial == 4 || trial == 5 {
                2
            } else {
                t.uint_span(1, 3)
            };
            let mut raw = Str::new();
            let mut want: Vec<Fts5RefPhrase> = Vec::new();
            let mut want_empty = false;
            for gi in 0..n_groups {
                if gi > 0 {
                    raw.push_str(" AND ");
                }
                let group_empty_only = if n_groups == 1 {
                    false
                } else if trial == 2 {
                    false
                } else if trial == 4 {
                    gi == 1
                } else if trial == 5 {
                    gi == 0
                } else {
                    t.pick(4) == 0
                };
                let n_items = if trial < 6 {
                    if n_groups == 1 { 2 } else { 1 }
                } else if n_groups == 1 {
                    t.uint_span(1, 5)
                } else {
                    t.uint_span(1, 3)
                };
                let mut group_has_term = false;
                for i in 0..n_items {
                    if i > 0 {
                        raw.push_str(" ");
                    }
                    let item = if group_empty_only {
                        Fts5QueryItem::Empty
                    } else if trial == 0 && i == 0 {
                        Fts5QueryItem::Word
                    } else if trial == 1 && i == 0 {
                        Fts5QueryItem::QuotedPair
                    } else if trial == 3 && i == 1 {
                        Fts5QueryItem::Empty
                    } else if n_groups == 1 {
                        FTS5_QUERY_ITEMS[t.pick(FTS5_QUERY_ITEMS.len() as u64) as usize]
                    } else {
                        FTS5_NONEMPTY_QUERY_ITEMS
                            [t.pick(FTS5_NONEMPTY_QUERY_ITEMS.len() as u64) as usize]
                    };
                    let prefix = if trial == 1 && i == 0 { true } else { t.bool() };
                    let mut toks: Vec<Str> = Vec::new();
                    match item {
                        Fts5QueryItem::Word => {
                            let w = &(*FTS5_VOCAB)[t.pick((*FTS5_VOCAB).len() as u64) as usize];
                            raw.push_str(w);
                            toks.push(w.to_text());
                        }
                        Fts5QueryItem::QuotedPair => {
                            let w1 = &(*FTS5_VOCAB)[t.pick((*FTS5_VOCAB).len() as u64) as usize];
                            let w2 = &(*FTS5_VOCAB)[t.pick((*FTS5_VOCAB).len() as u64) as usize];
                            let sep = if t.bool() { " " } else { "\"\"_" };
                            raw.push_str(&Str::from(format!("\"{w1}{sep}{w2}\"")));
                            toks.push(w1.to_text());
                            toks.push(w2.to_text());
                        }
                        Fts5QueryItem::Empty => {
                            raw.push_str(if t.bool() { "\"\"" } else { "\"_\"" })
                        }
                        Fts5QueryItem::JoinedPair => {
                            let w1 = &(*FTS5_VOCAB)[t.pick((*FTS5_VOCAB).len() as u64) as usize];
                            let w2 = &(*FTS5_VOCAB)[t.pick((*FTS5_VOCAB).len() as u64) as usize];
                            raw.push_str(&Str::from(format!("{w1}_{w2}")));
                            toks.push(w1.to_text());
                            toks.push(w2.to_text());
                        }
                    }
                    if prefix {
                        raw.push_str("*");
                    }
                    if !toks.is_empty() {
                        want.push(Fts5RefPhrase {
                            tokens: toks,
                            prefix,
                        });
                        group_has_term = true;
                    }
                }
                if !group_has_term {
                    want_empty = true;
                }
            }
            let mut ret: u64 = 0;
            let (got, got_empty) = fts_parse_match(tokenizer, raw.as_bytes(), &mut ret)?;
            assert!(
                got_empty == want_empty,
                "{}",
                Str::from(format!("empty flag for '{raw}'"))
            );
            assert!(
                got.len() == want.len(),
                "{}",
                Str::from(format!("phrase count for '{raw}'"))
            );
            for i in 0..want.len() as u64 {
                assert!(got[i as usize].prefix == want[i as usize].prefix);
                assert_eq!(
                    got[i as usize].tokens.len() as u64,
                    want[i as usize].tokens.len() as u64
                );
                for k in 0..want[i as usize].tokens.len() as u64 {
                    assert_fts5_token_eq(
                        &got[i as usize].tokens[k as usize],
                        &want[i as usize].tokens[k as usize],
                    );
                }
            }
        }
        Ok(())
    }
    (0..8).try_for_each(run)
}

// Seeded property tests (MemFs SQL oracles)
#[test]
fn seeded_fts5_external_content_dml_match_and_savepoints_match_oracle() -> TestResult {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        {
            let _fs = MemRoot::new();

            let db = Database::open_memory_rw()?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fts5_exec_all(
                db,
                &[
                    Str::lit("CREATE TABLE docs(id INTEGER PRIMARY KEY, a TEXT, b TEXT)"),
                    Str::lit(
                        "CREATE VIRTUAL TABLE f USING fts5(a, b, content='docs', content_rowid='id')",
                    ),
                    Str::lit("INSERT INTO f(f, rank) VALUES('pgsz', 64)"),
                    Str::lit(
                        "CREATE TRIGGER ai AFTER INSERT ON docs BEGIN INSERT INTO f(rowid, a, b) VALUES(new.id, new.a, new.b); END",
                    ),
                    Str::lit(
                        "CREATE TRIGGER ad AFTER DELETE ON docs BEGIN INSERT INTO f(f, rowid, a, b) VALUES('delete', old.id, old.a, old.b); END",
                    ),
                    Str::lit(
                        "CREATE TRIGGER au AFTER UPDATE ON docs BEGIN INSERT INTO f(f, rowid, a, b) VALUES('delete', old.id, old.a, old.b); INSERT INTO f(rowid, a, b) VALUES(new.id, new.a, new.b); END",
                    ),
                ],
            )?;
            let mut model: Vec<Fts5RefDoc> = Vec::new();
            let q_all = "SELECT rowid FROM f WHERE f MATCH ?1 ORDER BY rowid";
            let q_a = "SELECT rowid FROM f WHERE a MATCH ?1 ORDER BY rowid";
            for trial in 0u64..20 {
                let chosen = if trial < 3 {
                    Fts5DocOp::Insert
                } else if trial == 3 {
                    Fts5DocOp::Update
                } else if trial == 4 {
                    Fts5DocOp::Delete
                } else if trial == 5 {
                    Fts5DocOp::Savepoint
                } else {
                    FTS5_DOC_OPS[t.pick(FTS5_DOC_OPS.len() as u64) as usize]
                };
                let op = if model.is_empty()
                    && (matches!(chosen, Fts5DocOp::Update) || matches!(chosen, Fts5DocOp::Delete))
                {
                    Fts5DocOp::Savepoint
                } else {
                    chosen
                };
                match op {
                    Fts5DocOp::Insert => {
                        let id = (trial + 1) as i64;
                        let (wa, ta) = fts5_pick_words(&mut t, 1, 3);
                        let (wb, tb) = fts5_pick_words(&mut t, 0, 2);
                        let _ = db.exec_params(
                            "INSERT INTO docs VALUES(?1, ?2, ?3)",
                            &[OwnedVal::Int(id), OwnedVal::text(&ta), OwnedVal::text(&tb)],
                        )?;
                        model.push(Fts5RefDoc {
                            id,
                            col_a: wa,
                            col_b: wb,
                        });
                    }
                    Fts5DocOp::Update => {
                        let slot = t.pick(model.len() as u64);
                        let id = model[slot as usize].id;
                        let (wa, ta) = fts5_pick_words(&mut t, 0, 3);
                        let (wb, tb) = fts5_pick_words(&mut t, 0, 2);
                        let _ = db.exec_params(
                            "UPDATE docs SET a = ?1, b = ?2 WHERE id = ?3",
                            &[OwnedVal::text(&ta), OwnedVal::text(&tb), OwnedVal::Int(id)],
                        )?;
                        model[slot as usize].col_a = wa;
                        model[slot as usize].col_b = wb;
                    }
                    Fts5DocOp::Delete => {
                        let id = model[t.pick(model.len() as u64) as usize].id;
                        let _ =
                            db.exec_params("DELETE FROM docs WHERE id = ?1", &[OwnedVal::Int(id)])?;
                        model.retain(|doc| doc.id != id);
                    }
                    Fts5DocOp::Savepoint => {
                        let snap = model.clone();
                        let id = (100 + trial) as i64;
                        let (wa, ta) = fts5_pick_words(&mut t, 1, 2);
                        let probe = wa[0].to_text();
                        fts_t_exec(db, "SAVEPOINT sp")?;
                        let _ = db.exec_params(
                            "INSERT INTO docs VALUES(?1, ?2, '')",
                            &[OwnedVal::Int(id), OwnedVal::text(&ta)],
                        )?;
                        model.push(Fts5RefDoc {
                            id,
                            col_a: wa,
                            col_b: Vec::new(),
                        });
                        assert_fts5_match_ids(
                            db,
                            q_all,
                            &probe,
                            &ref_fts5_match_ids(
                                &model,
                                &[probe.to_text()],
                                Fts5MatchKind::Exact,
                                Fts5ColumnScope::All,
                            ),
                        )?;
                        if trial == 5 || t.bool() {
                            fts_t_exec(db, "ROLLBACK TO sp")?;
                            model = snap;
                        }
                        fts_t_exec(db, "RELEASE sp")?;
                    }
                }
                let w1 = &(*FTS5_VOCAB)[t.pick((*FTS5_VOCAB).len() as u64) as usize];
                let w2 = &(*FTS5_VOCAB)[t.pick((*FTS5_VOCAB).len() as u64) as usize];
                let p1 = [w1.to_text()];
                let p12 = [w1.to_text(), w2.to_text()];
                assert_fts5_match_ids(
                    db,
                    q_all,
                    w1,
                    &ref_fts5_match_ids(&model, &p1, Fts5MatchKind::Exact, Fts5ColumnScope::All),
                )?;
                assert_fts5_match_ids(
                    db,
                    q_a,
                    w1,
                    &ref_fts5_match_ids(&model, &p1, Fts5MatchKind::Exact, Fts5ColumnScope::First),
                )?;
                assert_fts5_match_ids(
                    db,
                    q_all,
                    "alp*",
                    &ref_fts5_match_ids(
                        &model,
                        &[Str::lit("alp")],
                        Fts5MatchKind::Prefix,
                        Fts5ColumnScope::All,
                    ),
                )?;
                assert_fts5_match_ids(
                    db,
                    q_all,
                    &Str::from(format!("\"{w1} {w2}\"")),
                    &ref_fts5_match_ids(&model, &p12, Fts5MatchKind::Exact, Fts5ColumnScope::All),
                )?;
                assert_fts5_match_ids(
                    db,
                    q_all,
                    &Str::from(format!("{w1} AND {w2}")),
                    &ref_fts5_match_both_ids(&model, w1, w2),
                )?;
            }
            Ok(())
        }
    }
    (0..8).try_for_each(run)
}

#[test]
fn seeded_fts5_contentless_delete_tombstones_and_savepoints_match_oracle() -> TestResult {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        {
            let _fs = MemRoot::new();

            let db = Database::open_memory_rw()?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fts5_exec_all(
                db,
                &[
                    Str::lit(
                        "CREATE VIRTUAL TABLE s USING fts5(a, b, content='', contentless_delete=1)",
                    ),
                    Str::lit("INSERT INTO s(s, rank) VALUES('pgsz', 64)"),
                ],
            )?;
            let mut model: Vec<Fts5RefDoc> = Vec::new();
            let q_all = "SELECT rowid FROM s WHERE s MATCH ?1 ORDER BY rowid";
            for trial in 0u64..20 {
                let id = if trial < 4 {
                    FTS5_EDGE_ROWIDS[trial as usize]
                } else {
                    FTS5_EDGE_ROWIDS[t.pick(FTS5_EDGE_ROWIDS.len() as u64) as usize]
                };
                let exists = model.iter().any(|doc| doc.id == id);
                if trial == 4 {
                    assert!(!model.is_empty());
                    let victim = model[0].id;
                    let _ =
                        db.exec_params("DELETE FROM s WHERE rowid = ?1", &[OwnedVal::Int(victim)])?;
                    model.retain(|doc| doc.id != victim);
                } else if trial == 5 {
                    assert!(!model.is_empty());
                    assert!(!model[0].col_a.is_empty());
                    let snap = model.clone();
                    let victim = model[0].id;
                    let probe = model[0].col_a[0].to_text();
                    fts_t_exec(db, "SAVEPOINT sp")?;
                    let _ =
                        db.exec_params("DELETE FROM s WHERE rowid = ?1", &[OwnedVal::Int(victim)])?;
                    model.retain(|doc| doc.id != victim);
                    assert_fts5_ids(
                        db,
                        "SELECT rowid FROM s ORDER BY rowid",
                        &[],
                        &ref_fts5_all_ids(&model),
                    )?;
                    assert_fts5_match_ids(
                        db,
                        q_all,
                        &probe,
                        &ref_fts5_match_ids(
                            &model,
                            &[probe.to_text()],
                            Fts5MatchKind::Exact,
                            Fts5ColumnScope::All,
                        ),
                    )?;
                    fts_t_exec(db, "ROLLBACK TO sp")?;
                    fts_t_exec(db, "RELEASE sp")?;
                    model = snap;
                } else if !exists {
                    let (wa, ta) = fts5_pick_words(&mut t, if trial < 4 { 1 } else { 0 }, 2);
                    let (wb, tb) = fts5_pick_words(&mut t, 0, 2);
                    let _ = db.exec_params(
                        "INSERT INTO s(rowid, a, b) VALUES(?1, ?2, ?3)",
                        &[OwnedVal::Int(id), OwnedVal::text(&ta), OwnedVal::text(&tb)],
                    )?;
                    model.push(Fts5RefDoc {
                        id,
                        col_a: wa,
                        col_b: wb,
                    });
                } else {
                    let _ =
                        db.exec_params("DELETE FROM s WHERE rowid = ?1", &[OwnedVal::Int(id)])?;
                    model.retain(|doc| doc.id != id);
                    if t.bool() {
                        let (wa, ta) = fts5_pick_words(&mut t, 1, 2);
                        let _ = db.exec_params(
                            "INSERT INTO s(rowid, a, b) VALUES(?1, ?2, '')",
                            &[OwnedVal::Int(id), OwnedVal::text(&ta)],
                        )?;
                        model.push(Fts5RefDoc {
                            id,
                            col_a: wa,
                            col_b: Vec::new(),
                        });
                    }
                }
                let w = &(*FTS5_VOCAB)[t.pick((*FTS5_VOCAB).len() as u64) as usize];
                let pw = [w.to_text()];
                assert_fts5_match_ids(
                    db,
                    q_all,
                    w,
                    &ref_fts5_match_ids(&model, &pw, Fts5MatchKind::Exact, Fts5ColumnScope::All),
                )?;
                assert_fts5_ids(
                    db,
                    "SELECT rowid FROM s ORDER BY rowid",
                    &[],
                    &ref_fts5_all_ids(&model),
                )?;
            }
            Ok(())
        }
    }
    (0..8).try_for_each(run)
}

// Deterministic MemFs SQL tests
#[test]
fn fts5_ddl_validation_collisions_introspection_and_unsupported_forms() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_ddl.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_fts5_error_cases(db, &(*FTS5_DDL_ERROR_CASES));
        // Valid external-content FTS5 DDL + IF NOT EXISTS no-op + default options.
        let create_ft = "CREATE VIRTUAL TABLE IF NOT EXISTS ft USING fts5(a, b, content='t', content_rowid='id', tokenize='unicode61 remove_diacritics 1', columnsize=1, detail=full)";
        fts_t_exec(db, create_ft)?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE IF NOT EXISTS ft USING fts5(a, b, content='t', content_rowid='id')",
        )?;
        assert_fts5_error(
            db,
            "CREATE VIRTUAL TABLE ft USING fts5(a, content='t')",
            Fts5ErrorKind::Sql,
        );
        // IF NOT EXISTS still validates DDL before returning NoChange.
        assert_fts5_error(
            db,
            "CREATE VIRTUAL TABLE IF NOT EXISTS ft USING fts5(a, prefix='2')",
            Fts5ErrorKind::Unsupported,
        );
        // Collisions with tables, views, indexes, and shadow tables.
        assert_fts5_error(db, "CREATE TABLE ft(x INT)", Fts5ErrorKind::Sql);
        fts_t_exec(db, "CREATE TABLE IF NOT EXISTS ft(x INT)")?;
        assert_fts5_error(db, "CREATE VIEW ft AS SELECT 1", Fts5ErrorKind::Sql);
        fts_t_exec(db, "CREATE VIEW IF NOT EXISTS ft AS SELECT 1")?;
        assert_fts5_error(db, "DROP VIEW ft", Fts5ErrorKind::Sql);
        fts_t_exec(
            db,
            "CREATE TABLE base(x INT); CREATE TABLE pre_data(x INT);",
        )?;
        assert_fts5_error_cases(
            db,
            &[
                (
                    Str::lit("CREATE VIRTUAL TABLE pre USING fts5(x, content='base')"),
                    Fts5ErrorKind::Sql,
                ),
                (Str::lit("CREATE INDEX ft ON base(x)"), Fts5ErrorKind::Sql),
                (Str::lit("CREATE INDEX ix_ft ON ft(a)"), Fts5ErrorKind::Sql),
            ],
        );
        // Shadow table protection and unsupported direct DML on virtual tables.
        assert_fts5_error_cases(db, &(*FTS5_DIRECT_DML_ERRORS));
        // Canonical sqlite_schema SQL strips IF NOT EXISTS and stores rootpage=0.
        let schema_q = "SELECT sql, rootpage FROM sqlite_schema WHERE name = 'ft'";
        assert_eq!(fts5_row_count(db, schema_q)?, 1);
        let want_sql = "CREATE VIRTUAL TABLE ft USING fts5(a, b, content='t', content_rowid='id', tokenize='unicode61 remove_diacritics 1', columnsize=1, detail=full)";
        assert_eq!(&*fts_t_str_at(db, schema_q, 0, 0)?, &*want_sql);
        assert_eq!(&*fts_t_str_at(db, schema_q, 0, 1)?, "0");
        // PRAGMA table_info and table_xinfo expose declared and hidden columns.
        assert_eq!(fts5_row_count(db, "PRAGMA table_info(ft)")?, 2);
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_info(ft)", 0, 1)?, "a");
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_info(ft)", 1, 1)?, "b");
        assert_eq!(fts5_row_count(db, "PRAGMA table_xinfo(ft)")?, 4);
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_xinfo(ft)", 2, 1)?, "ft");
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_xinfo(ft)", 2, 6)?, "1");
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_xinfo(ft)", 3, 1)?, "rank");
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_xinfo(ft)", 3, 6)?, "1");
        // Quoted virtual table names with single and double quotes.
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE \"o'ft\" USING fts5(\"a b\", content='t', tokenize='unicode61')",
        )?;
        fts_t_exec(db, "DROP TABLE \"o'ft\"")?;
        // DROP TABLE removes virtual table plus all 4 shadow tables.
        fts_t_exec(db, "DROP TABLE ft")?;
        fts_t_exec(db, "DROP TABLE IF EXISTS ft")?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'ft%'"
            )?,
            0
        );
        Ok(())
    }
}

#[test]
fn fts5_notes_schema_alter_add_column_with_triggers_and_trigger_sync() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/notes.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_init_notes(db)?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(body_text, source_tag, content='notes', content_rowid='id')",
        )?;
        assert_eq!(b10e_read_i64(db, "PRAGMA user_version")?, 2);
        // Non-ADD ALTER TABLE stays refused when triggers exist.
        assert_fts5_error_cases(
            db,
            &[
                (
                    Str::lit("ALTER TABLE notes RENAME TO notes2"),
                    Fts5ErrorKind::Unsupported,
                ),
                (
                    Str::lit("ALTER TABLE notes DROP COLUMN format_ms"),
                    Fts5ErrorKind::Unsupported,
                ),
                (
                    Str::lit("ALTER TABLE notes RENAME COLUMN format_ms TO fm"),
                    Fts5ErrorKind::Unsupported,
                ),
            ],
        );
        // Insert rows and verify changes() / last_insert_rowid() are not polluted by triggers.
        fts_t_exec(
            db,
            "INSERT INTO notes (created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (100, 'draft1', 'Hello world from Notes', 'org.example.notes', 'm1', 1000, 50, 4)",
        )?;
        assert_eq!(db.changes(), 1);
        assert_eq!(db.last_insert_rowid(), 1);
        fts_t_exec(
            db,
            "INSERT INTO notes (created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (200, 'draft2', 'Hello there wonderful', 'org.example.reader', 'm1', 1200, 60, 3)",
        )?;
        assert_eq!(db.last_insert_rowid(), 2);
        fts_t_exec(
            db,
            "INSERT INTO notes (created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (200, 'draft3', 'Another world update', 'org.example.notes', 'm1', 800, 40, 3)",
        )?;
        assert_eq!(db.last_insert_rowid(), 3);
        let q_rows = "SELECT t.id FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH ?1 ORDER BY t.created_ms DESC, t.id DESC LIMIT ?2";
        let q_cnt = "SELECT COUNT(*) FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH ?1";
        // Reuse one prepared statement across bind/step/reset cycles.
        let mut st = db.prepare(q_rows)?;
        let r_res = 'try_4: {
            match st.bind(1, &OwnedVal::text("\"hel\"*")) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match assert_fts5_step_ints(&mut st, db, &[2, 1]) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(1, &OwnedVal::text("\"hel\"* \"wor\"*")) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match assert_fts5_step_ints(&mut st, db, &[1]) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(1, &OwnedVal::text("\"example\"*")) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match assert_fts5_step_ints(&mut st, db, &[3, 2]) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = r_res {
            return Err(e.into());
        }
        assert_fts5_match_ids(db, q_cnt, "\"wor\"*", &[2])?;
        assert_fts5_ids(
            db,
            q_rows,
            &[OwnedVal::text("\"notes\"*"), OwnedVal::Int(10)],
            &[3, 1],
        )?;
        // Metadata-only UPDATE fires au trigger (delete + reinsert same terms).
        fts_t_exec(
            db,
            "UPDATE notes SET attachment_path = 'doc-1.txt', attachment_bytes = 4096 WHERE id = 1",
        )?;
        assert_eq!(db.changes(), 1);
        assert_fts5_ids(
            db,
            q_rows,
            &[OwnedVal::text("\"hel\"* \"wor\"*"), OwnedVal::Int(10)],
            &[1],
        )?;
        // Text-changing UPDATE replaces old terms with new terms.
        fts_t_exec(
            db,
            "UPDATE notes SET prev_body_text = body_text, body_text = 'Goodbye moon from Notes' WHERE id = 1",
        )?;
        assert_fts5_ids(
            db,
            q_rows,
            &[OwnedVal::text("\"hel\"* \"wor\"*"), OwnedVal::Int(10)],
            &[],
        )?;
        assert_fts5_ids(
            db,
            q_rows,
            &[OwnedVal::text("\"good\"* \"moon\"*"), OwnedVal::Int(10)],
            &[1],
        )?;
        assert_fts5_ids(
            db,
            q_rows,
            &[OwnedVal::text("\"hel\"*"), OwnedVal::Int(10)],
            &[2],
        )?;
        // DELETE removes row from index without polluting changes().
        fts_t_exec(db, "DELETE FROM notes WHERE id = 2")?;
        assert_eq!(db.changes(), 1);
        assert_fts5_ids(
            db,
            q_rows,
            &[OwnedVal::text("\"hel\"*"), OwnedVal::Int(10)],
            &[],
        )?;
        assert_fts5_match_ids(db, q_cnt, "\"example\"*", &[2])?;
        // DELETE ALL clears index and resets docsize cleanly.
        fts_t_exec(db, "DELETE FROM notes")?;
        assert_eq!(db.changes(), 2);
        assert_fts5_match_ids(db, q_cnt, "\"example\"*", &[0])?;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM notes_fts_docsize")?,
            0
        );
        Ok(())
    }
}

#[test]
fn fts5_match_syntax_phrase_prefix_unicode61_and_error_parity() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_match.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE docs(id INTEGER PRIMARY KEY, a TEXT, b TEXT)"),
                Str::lit(
                    "CREATE VIRTUAL TABLE f USING fts5(a, b, content='docs', content_rowid='id')",
                ),
                Str::lit(
                    "INSERT INTO docs VALUES(1, 'foo_bar baz', 'app1'), (2, 'foo_bartender', 'app2'), (3, 'foo qux bar', 'app3'), (4, 'café NAÏVE Straße', '日本'), (5, 'cafe\u{0301} naive', '東京タワー'), (6, 'Привет мир 한국어', 'foobar'), (7, 'apple apricot', 'fruit')",
                ),
                Str::lit("INSERT INTO f(rowid, a, b) SELECT id, a, b FROM docs"),
            ],
        )?;
        let q = "SELECT rowid FROM f WHERE f MATCH ?1 ORDER BY rowid";
        // Phrase prefix across separator `_` must be adjacent in the same column.
        assert_fts5_match_ids(db, q, "\"foo_bar\"*", &[1, 2])?;
        assert_fts5_match_ids(db, q, "\"foo_bar\"", &[1])?;
        assert_fts5_match_ids(db, q, "\"foo_\"*", &[1, 2, 3, 6])?;
        assert_fts5_match_ids(db, q, "\"foo_\"", &[1, 2, 3])?;
        // Empty-token quoted expressions return [] alone, and are ignored beside another term.
        assert_fts5_match_ids(db, q, "\"_\"*", &[])?;
        assert_fts5_match_ids(db, q, "\"\"", &[])?;
        assert_fts5_match_ids(db, q, "\"   \"*", &[])?;
        assert_fts5_match_ids(db, q, "\"baz\" \"_\"", &[1])?;
        // Explicit AND and constant expression RHS.
        assert_fts5_match_ids(db, q, "\"foo\" AND \"qux\"", &[3])?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH '\"ba' || 'z\"'",
            &[],
            &[1],
        )?;
        // UTF-8 unicode61: precomposed, combining diacritic, sharp s != ss, Cyrillic, CJK, Korean.
        assert_fts5_match_ids(db, q, "\"cafe\"*", &[4, 5])?;
        assert_fts5_match_ids(db, q, "\"CAFÉ\"*", &[4, 5])?;
        assert_fts5_match_ids(db, q, "\"naive\"", &[4, 5])?;
        assert_fts5_match_ids(db, q, "\"straße\"", &[4])?;
        assert_fts5_match_ids(db, q, "\"strasse\"", &[])?;
        assert_fts5_match_ids(db, q, "\"привет\"", &[6])?;
        assert_fts5_match_ids(db, q, "\"東\"*", &[5])?;
        assert_fts5_match_ids(db, q, "\"한국\"*", &[6])?;
        // Deleting one prefix sibling leaves the other intact.
        fts_t_exec(
            db,
            "INSERT INTO f(f, rowid, a, b) VALUES('DELETE', 7, 'apple', '')",
        )?;
        assert_fts5_match_ids(db, q, "\"apple\"", &[])?;
        assert_fts5_match_ids(db, q, "\"ap\"*", &[1, 2, 3, 7])?;
        // Column-scoped MATCH, alias qualification, and external content reads.
        assert_fts5_ids(db, "SELECT rowid FROM f WHERE a MATCH '\"ap\"*'", &[], &[7])?;
        assert_fts5_ids(
            db,
            "SELECT x.rowid FROM f x WHERE x.f MATCH '\"qux\"'",
            &[],
            &[3],
        )?;
        assert_fts5_error(
            db,
            "SELECT x.rowid FROM f x WHERE x MATCH '\"qux\"'",
            Fts5ErrorKind::NotFound,
        );
        let qux_q = "SELECT rowid, a FROM f WHERE f MATCH '\"qux\"'";
        assert_eq!(fts5_row_count(db, qux_q)?, 1);
        assert_eq!(&*fts_t_str_at(db, qux_q, 0, 0)?, "3");
        assert_eq!(&*fts_t_str_at(db, qux_q, 0, 1)?, "foo qux bar");
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM f")?, 7);
        // Subquery, LEFT JOIN with MATCH in ON/WHERE, ambiguity, multi-MATCH, and self-join.
        assert_fts5_ids(
            db,
            "SELECT id FROM docs WHERE id IN (SELECT rowid FROM f WHERE f MATCH '\"qux\"')",
            &[],
            &[3],
        )?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM docs d LEFT JOIN f x ON d.id = x.rowid AND x.f MATCH '\"qux\"'"
            )?,
            7
        );
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM docs d LEFT JOIN f x ON d.id = x.rowid WHERE x.f MATCH '\"qux\"'"
            )?,
            1
        );
        assert_fts5_error(
            db,
            "SELECT d.id FROM docs d JOIN f x ON d.id = x.rowid WHERE a MATCH '\"qux\"'",
            Fts5ErrorKind::Ambiguous,
        );
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH '\"foo\"*' AND f MATCH '\"bar\"' ORDER BY rowid",
            &[],
            &[1, 3],
        )?;
        assert_fts5_error(
            db,
            "SELECT f1.rowid FROM f f1 JOIN f f2 ON f1.rowid = f2.rowid WHERE f MATCH '\"qux\"'",
            Fts5ErrorKind::Ambiguous,
        );
        assert_fts5_ids(
            db,
            "SELECT f1.rowid FROM f f1 JOIN f f2 ON f1.rowid = f2.rowid WHERE f1.f MATCH '\"foo\"' AND f2.f MATCH '\"qux\"'",
            &[],
            &[3],
        )?;
        // Error parity: NULL/empty/bad syntax -> Sql; OR/NOT/NEAR/non-FTS -> Unsupported.
        assert_fts5_error_cases(db, &(*FTS5_MATCH_ERROR_CASES));
        assert_fts5_prepare_unsupported(db, "SELECT 1 MATCH 2")?;
        assert_fts5_error(
            db,
            "SELECT id FROM docs WHERE a MATCH 'foo'",
            Fts5ErrorKind::Unsupported,
        );
        // Non-rowid-alias content_rowid.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TABLE ext(k INT, body TEXT); INSERT INTO ext VALUES(100, 'zebra'), (200, 'yak');",
                ),
                Str::lit(
                    "CREATE VIRTUAL TABLE fext USING fts5(body, content='ext', content_rowid='k')",
                ),
                Str::lit("INSERT INTO fext(rowid, body) SELECT k, body FROM ext"),
            ],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM fext WHERE fext MATCH 'zebra'",
            &[],
            &[100],
        )?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT body FROM fext WHERE fext MATCH 'yak'", 0, 0)?,
            "yak"
        );
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM fext")?, 2);
        Ok(())
    }
}

#[test]
fn fts5_rollback_savepoints_empty_docs_extreme_rowids_memory_and_compaction() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_tx.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT)"),
                Str::lit(
                    "CREATE VIRTUAL TABLE ft USING fts5(a, b, content='t', content_rowid='id')",
                ),
            ],
        )?;
        // Delete on empty index fails Corrupt (matching SQLite); omitted rowid is a no-op.
        assert_fts5_error(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 1, 'x', '')",
            Fts5ErrorKind::Corrupt,
        );
        fts_t_exec(db, "INSERT INTO ft(ft, a, b) VALUES('delete', 'x', '')")?;
        assert_fts5_error(
            db,
            "INSERT INTO ft(ft) VALUES('rebuild')",
            Fts5ErrorKind::Unsupported,
        );
        // Empty-token document does not create a segment.
        fts_t_exec(db, "INSERT INTO ft(rowid, a, b) VALUES(1, '   ', NULL)")?;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM ft_data WHERE id > 10")?,
            0
        );
        fts_t_exec(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 1, '   ', NULL)",
        )?;
        // Savepoint rollback and transaction rollback.
        fts5_exec_all(
            db,
            &[
                Str::lit("BEGIN"),
                Str::lit("INSERT INTO ft(rowid, a, b) VALUES(10, 'alpha', 'one')"),
                Str::lit("SAVEPOINT sp1"),
                Str::lit("INSERT INTO ft(rowid, a, b) VALUES(11, 'beta', 'two')"),
                Str::lit("INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 10, 'alpha', 'one')"),
            ],
        )?;
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'alpha'", &[], &[])?;
        fts_t_exec(db, "ROLLBACK TO sp1")?;
        fts_t_exec(db, "RELEASE sp1")?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM ft WHERE ft MATCH 'alpha'",
            &[],
            &[10],
        )?;
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'beta'", &[], &[])?;
        fts_t_exec(db, "ROLLBACK")?;
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'alpha'", &[], &[])?;
        // Automatic rowid, omitted column list, and extreme i64 rowids.
        fts_t_exec(db, "INSERT INTO ft VALUES('auto', 'row')")?;
        assert_eq!(db.last_insert_rowid(), 1);
        fts_t_exec(
            db,
            "INSERT INTO ft(rowid, a, b) VALUES(-9223372036854775808, 'ext', ''), (-1, 'ext', ''), (0, 'ext', ''), (9223372036854775807, 'ext', '')",
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM ft WHERE ft MATCH 'ext' ORDER BY rowid",
            &[],
            &[i64::MIN, -1, 0, i64::MAX],
        )?;
        // Compaction across 60 single-row commits (40 inserts, 20 deletes) with pgsz = 64.
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f2 USING fts5(a, content='t', content_rowid='id')",
        )?;
        let _ = db.exec_params(
            "INSERT INTO f2(f2, rank) VALUES('pgsz', ?1)",
            &[OwnedVal::Int(FTS5_SMALL_PGSZ)],
        )?;
        for r in 1u64..=40 {
            let rid = r as i64;
            let text = Str::from(format!("shared item_{r} tag{r}"));
            let _ = db.exec_params(
                "INSERT INTO f2(rowid, a) VALUES(?1, ?2)",
                &[OwnedVal::Int(rid), OwnedVal::text(&text)],
            )?;
            if r % 2 == 0 {
                let _ = db.exec_params(
                    "INSERT INTO f2(f2, rowid, a) VALUES('delete', ?1, ?2)",
                    &[OwnedVal::Int(rid), OwnedVal::text(&text)],
                )?;
            }
        }
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'shared'")?,
            20
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH '\"item\"*'")?,
            20
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'tag17'")?,
            1
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'tag18'")?,
            0
        );
        // Also verify :memory: database.
        let mdb = Database::open_memory_rw()?;
        let mut mdb_scope = Scoped::new(mdb, Database::close);
        let mdb = &mut *mdb_scope;
        fts_t_init_notes(mdb)?;
        fts_t_exec(
            mdb,
            "INSERT INTO notes (created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (1, 'r', 'memory test', 'org.example.notes', 'm', 1, 1, 2)",
        )?;
        assert_eq!(
            b10e_read_i64(
                mdb,
                "SELECT count(*) FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH '\"mem\"*'"
            )?,
            1
        );
        Ok(())
    }
}

#[test]
fn fts5_shadow_locks_tokenize_quoting_match_grammar_subqueries_counters_and_token_cap() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_locks.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT)"),
                Str::lit(
                    "CREATE VIRTUAL TABLE f USING fts5(a, b, content='t', content_rowid='id')",
                ),
            ],
        )?;
        assert_fts5_error_cases(db, &(*FTS5_LOCK_ERROR_CASES));
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE gt1 USING fts5(x, content='t', tokenize=\"unicode61 'remove_diacritics' '1'\")",
        )?;
        fts_t_exec(db, "DROP TABLE gt1")?;
        fts_t_exec(
            db,
            &Str::from(format!(
                "INSERT INTO f(f, rank) VALUES('pgsz', {FTS_MIN_PGSZ})"
            )),
        )?;
        fts_t_exec(
            db,
            &Str::from(format!(
                "INSERT INTO f(f, rank) VALUES('pgsz', {FTS_DEFAULT_PGSZ})"
            )),
        )?;
        fts_t_exec(db, "CREATE TABLE u(x TEXT); CREATE TABLE v(y TEXT);")?;
        assert_fts5_prepare_unsupported(
            db,
            "SELECT u.x FROM u JOIN v ON u.x = v.y WHERE u.x MATCH 'foo'",
        )?;
        // Explicit empty conjunction vs implicit whitespace, and AND*/OR*/NOT*.
        fts_t_exec(
            db,
            "INSERT INTO t VALUES(1, 'foo bar', 'x'), (2, 'baz qux', 'y')",
        )?;
        fts_t_exec(db, "INSERT INTO f(rowid, a, b) SELECT id, a, b FROM t")?;
        let empty_conj: [(Str, i64); 5] = [
            (Str::lit("foo \"\""), 1),
            (Str::lit("foo \"_\"*"), 1),
            (Str::lit("foo AND \"\""), 0),
            (Str::lit("\"\" AND foo"), 0),
            (Str::lit("foo AND \"_\"*"), 0),
        ];
        for (query, want) in empty_conj.iter() {
            assert_fts5_match_ids(
                db,
                "SELECT count(*) FROM f WHERE f MATCH ?1",
                query,
                &[*want],
            )?;
        }
        assert_fts5_error_cases(
            db,
            &[
                (
                    Str::lit("SELECT rowid FROM f WHERE f MATCH 'AND*'"),
                    Fts5ErrorKind::Sql,
                ),
                (
                    Str::lit("SELECT rowid FROM f WHERE f MATCH 'OR*'"),
                    Fts5ErrorKind::Sql,
                ),
                (
                    Str::lit("SELECT rowid FROM f WHERE f MATCH 'NOT*'"),
                    Fts5ErrorKind::Sql,
                ),
                (
                    Str::lit(
                        "WITH d(a) AS (VALUES('foo')) SELECT x.rowid FROM f x JOIN d ON 1 WHERE a MATCH 'foo'",
                    ),
                    Fts5ErrorKind::Ambiguous,
                ),
                (
                    Str::lit(
                        "SELECT x.rowid FROM f x JOIN f y ON x.rowid = y.rowid AND f MATCH 'foo'",
                    ),
                    Fts5ErrorKind::Ambiguous,
                ),
                (
                    Str::lit("SELECT rowid FROM f WHERE f MATCH (SELECT 'foo')"),
                    Fts5ErrorKind::Unsupported,
                ),
                (
                    Str::lit(
                        "SELECT rowid FROM f WHERE f MATCH coalesce((SELECT a FROM t WHERE t.id = f.rowid LIMIT 1), 'foo')",
                    ),
                    Fts5ErrorKind::Unsupported,
                ),
            ],
        );
        // Correlated DML subquery with outer MATCH RHS resolves per row.
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE qs(id INTEGER PRIMARY KEY, term TEXT, n INT)"),
                Str::lit("INSERT INTO qs VALUES(1, 'foo', -1), (2, 'none', -1), (3, 'baz', -1)"),
                Str::lit("UPDATE qs SET n = (SELECT count(*) FROM f WHERE f MATCH qs.term)"),
            ],
        )?;
        assert_fts5_ids(db, "SELECT n FROM qs ORDER BY id", &[], &[1, 0, 1])?;
        // Column referenced only inside a subquery is still loaded from external content.
        fts_t_exec(
            db,
            "CREATE TABLE tags(v TEXT); INSERT INTO tags VALUES('foo bar');",
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'foo' AND EXISTS(SELECT 1 FROM tags WHERE tags.v = f.a)",
            &[],
            &[1],
        )?;
        // Declared non-PK rowid column and numeric TEXT content_rowid.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TABLE dr(rowid INTEGER, x TEXT); INSERT INTO dr VALUES(12, 'hello');",
                ),
                Str::lit("CREATE VIRTUAL TABLE fdr USING fts5(x, content='dr')"),
                Str::lit("INSERT INTO fdr(rowid, x) VALUES(12, 'hello')"),
                Str::lit("CREATE TABLE tk(k TEXT, x TEXT); INSERT INTO tk VALUES('27', 'world');"),
                Str::lit("CREATE VIRTUAL TABLE ftk USING fts5(x, content='tk', content_rowid='k')"),
                Str::lit("INSERT INTO ftk(rowid, x) VALUES(27, 'world')"),
            ],
        )?;
        assert_fts5_cells(
            db,
            &[
                (Str::lit("SELECT rowid, x FROM fdr"), 0, Str::lit("12")),
                (
                    Str::lit("SELECT rowid, x FROM fdr WHERE fdr MATCH 'hello'"),
                    1,
                    Str::lit("hello"),
                ),
                (
                    Str::lit("SELECT rowid, x FROM ftk WHERE ftk MATCH 'world'"),
                    1,
                    Str::lit("world"),
                ),
            ],
        )?;
        // Trigger-internal changes()/last_insert_rowid() and top-level delete last_insert_rowid() == 0.
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE src(id INTEGER PRIMARY KEY, x TEXT)"),
                Str::lit("CREATE TABLE log(c INT, r INT)"),
                Str::lit(
                    "CREATE VIRTUAL TABLE fsrc USING fts5(x, content='src', content_rowid='id')",
                ),
                Str::lit(
                    "CREATE TRIGGER src_ai AFTER INSERT ON src BEGIN INSERT INTO fsrc(rowid, x) VALUES(new.id + 10, new.x); INSERT INTO log VALUES(changes(), last_insert_rowid()); END",
                ),
                Str::lit("INSERT INTO src VALUES(5, 'please')"),
            ],
        )?;
        assert_eq!(db.changes(), 1);
        assert_eq!(db.last_insert_rowid(), 5);
        assert_eq!(&*fts_t_str_at(db, "SELECT c, r FROM log", 0, 0)?, "1");
        assert_eq!(&*fts_t_str_at(db, "SELECT c, r FROM log", 0, 1)?, "15");
        fts_t_exec(
            db,
            "INSERT INTO fsrc(fsrc, rowid, x) VALUES('delete', 15, 'please')",
        )?;
        assert_eq!(db.changes(), 1);
        assert_eq!(db.last_insert_rowid(), 0);
        // Token truncation at FTS_MAX_TOKEN_BYTES (32,768) matches SQLite without failing ResourceLimit.
        let big = "a".repeat(FTS_MAX_TOKEN_BYTES as usize);
        let _ = db.exec_params(
            "INSERT INTO f(rowid, a, b) VALUES(99, ?1, '')",
            &[OwnedVal::text(&Str::from(format!("{big}b")))],
        )?;
        assert_fts5_match_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH ?1",
            &Str::from(format!("{big}c")),
            &[99],
        )?;
        Ok(())
    }
}

#[test]
fn fts5_drift_corrupt_laziness_content_rowid_affinity_and_rhs_rowid_shadowing() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_drift.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Missing external-content row fails Corrupt only when a declared column of the drifted row is read.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TABLE d(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO d VALUES(1, 'alpha'), (2, 'alpha');",
                ),
                Str::lit(
                    "CREATE VIRTUAL TABLE f USING fts5(body, content='d', content_rowid='id')",
                ),
                Str::lit("INSERT INTO f(rowid, body) VALUES(1, 'alpha'), (2, 'alpha')"),
                Str::lit("DELETE FROM d WHERE id = 2"),
            ],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'alpha' ORDER BY rowid",
            &[],
            &[1, 2],
        )?;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'alpha'")?,
            2
        );
        assert_fts5_error_cases(
            db,
            &[
                (
                    Str::lit("SELECT rowid, body FROM f WHERE f MATCH 'alpha'"),
                    Fts5ErrorKind::Corrupt,
                ),
                (
                    Str::lit("SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid = 2"),
                    Fts5ErrorKind::Corrupt,
                ),
                (
                    Str::lit(
                        "SELECT rowid, body FROM f WHERE f MATCH 'alpha' ORDER BY rowid DESC LIMIT 1",
                    ),
                    Fts5ErrorKind::Corrupt,
                ),
            ],
        );
        assert_fts5_cells(
            db,
            &[
                (
                    Str::lit("SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid = 1"),
                    1,
                    Str::lit("alpha"),
                ),
                (
                    Str::lit("SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid < 2"),
                    1,
                    Str::lit("alpha"),
                ),
                (
                    Str::lit("SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid != 2"),
                    1,
                    Str::lit("alpha"),
                ),
                (
                    Str::lit(
                        "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid IN (1, 99)",
                    ),
                    1,
                    Str::lit("alpha"),
                ),
                (
                    Str::lit(
                        "SELECT rowid, body FROM f WHERE f MATCH 'alpha' ORDER BY rowid LIMIT 1",
                    ),
                    1,
                    Str::lit("alpha"),
                ),
            ],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND body = 'nope' AND rowid = 1",
            &[],
            &[],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid NOT IN (2, 3)",
            &[],
            &[1],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND 0",
            &[],
            &[],
        )?;
        // Ordered LIMIT/OFFSET, wildcards, aliases, ordinals, and folded uncorrelated predicates skip drifted rows.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TABLE doff(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO doff VALUES(1, 'alpha 1'), (2, 'alpha 2'), (3, 'alpha 3');",
                ),
                Str::lit(
                    "CREATE VIRTUAL TABLE foff USING fts5(body, content='doff', content_rowid='id')",
                ),
                Str::lit(
                    "INSERT INTO foff(rowid, body) VALUES(1, 'alpha 1'), (2, 'alpha 2'), (3, 'alpha 3')",
                ),
                Str::lit("DELETE FROM doff WHERE id IN (1, 3)"),
            ],
        )?;
        assert_fts5_cells(db, &(*FTS5_DRIFT_SLICE_CASES))?;
        for sql in (*FTS5_DRIFT_EMPTY_SQL).iter() {
            assert_fts5_ids(db, sql, &[], &[])?;
        }
        assert_fts5_ids(
            db,
            "SELECT rowid FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid ASC LIMIT -1 OFFSET 1",
            &[],
            &[2, 3],
        )?;
        assert_fts5_error(
            db,
            "SELECT body FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid ASC LIMIT -1 OFFSET 1",
            Fts5ErrorKind::Corrupt,
        );
        // Prepared DESC LIMIT ?1 OFFSET ?2 with missing rows 1 and 3, then re-bind to hit row 3.
        {
            let mut pst = db.prepare("SELECT rowid, body FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid DESC LIMIT ?1 OFFSET ?2")?;
            let res1 = 'try_5: {
                match pst.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                match pst.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                match assert_fts5_step_ints(&mut pst, db, &[2]) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                match pst.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                match pst.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                match pst.bind(2, &OwnedVal::Int(0)) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                assert!(matches!(pst.step(db), Err(Error::Corrupt)));
                Ok(())
            };
            let fin1 = checked_finish(pst, db);
            assert!(matches!(fin1, Ok(_) | Err(Error::Corrupt)));
            if let Err(e) = res1 {
                return Err(e.into());
            }
        }
        // Prepared DESC LIMIT ?1 and wildcard LIMIT ?1 OFFSET ?2 with missing row 1 and valid row 2.
        fts_t_exec(
            db,
            "DELETE FROM doff; INSERT INTO doff VALUES(2, 'only two');",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO foff(foff, rowid, body) VALUES('delete', 3, 'alpha 3')",
        )?;
        {
            let mut pst2 = db.prepare("SELECT rowid, body FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid DESC LIMIT ?1")?;
            let res2 = 'try_6: {
                match pst2.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                match assert_fts5_step_ints(&mut pst2, db, &[2]) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }
                Ok(())
            };
            checked_finish(pst2, db)?;
            if let Err(e) = res2 {
                return Err(e.into());
            }
            let mut pst3 = db.prepare(
                "SELECT * FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid LIMIT ?1 OFFSET ?2",
            )?;
            let res3 = 'try_7: {
                match pst3.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                match pst3.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                assert!(matches!(
                    match pst3.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    },
                    StepResult::Row
                ));
                let OwnedVal::Text(pbody3) = (match pst3.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) else {
                    break 'try_7 Err(Error::Corrupt);
                };
                assert_eq!(&*bytes_to_str(pbody3).unwrap_or_default(), "only two");
                assert!(matches!(
                    match pst3.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    },
                    StepResult::Done
                ));
                Ok(())
            };
            checked_finish(pst3, db)?;
            if let Err(e) = res3 {
                return Err(e.into());
            }
        }
        // ORDER BY bare name shadowed by a SELECT alias sorts by the alias, not physical rowid.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TABLE dal(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO dal VALUES(1, 'alpha z'), (2, 'alpha a');",
                ),
                Str::lit(
                    "CREATE VIRTUAL TABLE fal USING fts5(body, content='dal', content_rowid='id')",
                ),
                Str::lit("INSERT INTO fal(rowid, body) VALUES(1, 'alpha z'), (2, 'alpha a')"),
            ],
        )?;
        assert_fts5_cells(db, &(*FTS5_ALIAS_ORDER_CASES))?;
        // Repeated large bound ?1 in rowid IN list does not duplicate bytes into FtsSourcePlan.
        let big_in_val = "x".repeat(65_536);
        let mut in_sql = Str::with_capacity(1024);
        in_sql.push_str("SELECT rowid FROM fal WHERE fal MATCH 'alpha' AND rowid IN (");
        for in_i in 0u64..64 {
            if in_i > 0 {
                in_sql.push_str(",");
            }
            in_sql.push_str("?1");
        }
        in_sql.push_str(", 2)");
        assert_fts5_ids(db, &in_sql, &[OwnedVal::text(&big_in_val)], &[2])?;
        // Repeated 8 MiB bound ?1 across 64 MATCH conjuncts deduplicates into one pooled entry.
        let mut big_q = vec![b' '; (8 * FTS5_ONE_MIB) as usize];
        let prefix = "alpha";
        for i in 0..prefix.len() as u64 {
            big_q[i as usize] = prefix.as_bytes()[i as usize];
        }
        let mut m_sql = Str::with_capacity(2048);
        m_sql.push_str("SELECT rowid FROM fal WHERE ");
        for mi in 0u64..64 {
            if mi > 0 {
                m_sql.push_str(" AND ");
            }
            m_sql.push_str(if (mi & 1) == 0 {
                "fal MATCH ?1"
            } else {
                "body MATCH ?1"
            });
        }
        assert_fts5_ids(db, &m_sql, &[OwnedVal::Text(big_q)], &[1, 2])?;
        // Non-literal expressions stay uncached and do not collide in lit_cache.
        assert_fts5_ids(
            db,
            "SELECT rowid FROM fal WHERE fal MATCH 'al' || 'pha' AND fal MATCH 'al' || 'pha' AND fal MATCH 'zz' || 'zz'",
            &[],
            &[],
        )?;
        // Computed MATCH RHS expressions charge the 128 MiB MAX_RETAINED pool directly:
        // 2 x 50 MB fits; 3 x 50 MB fails ResourceLimit.
        assert_fts5_ids(
            db,
            "SELECT rowid FROM fal WHERE fal MATCH printf('%50000000s', 'alpha') AND fal MATCH printf('%50000000s', 'beta')",
            &[],
            &[],
        )?;
        assert!(matches!(
            fts_t_ids(
                db,
                "SELECT rowid FROM fal WHERE fal MATCH printf('%50000000s', 'a') AND fal MATCH printf('%50000000s', 'b') AND fal MATCH printf('%50000000s', 'c')",
                &[]
            ),
            Err(Error::ResourceLimit)
        ));
        // Nested derived-table MATCH pools share Scope.retained; sequential siblings refund on exit.
        let nested_big = "SELECT f3.rowid FROM fal AS f3 JOIN (SELECT f2.rowid AS r2 FROM fal AS f2 JOIN (SELECT f1.rowid AS r1 FROM fal AS f1 WHERE fal MATCH printf('%50000000s', 'alpha')) AS s1 ON s1.r1 = f2.rowid WHERE fal MATCH printf('%50000000s', 'alpha')) AS s2 ON s2.r2 = f3.rowid WHERE fal MATCH printf('%50000000s', 'alpha')";
        assert!(matches!(
            fts_t_ids(db, nested_big, &[]),
            Err(Error::ResourceLimit)
        ));
        let sibling_big = "SELECT s1.r FROM (SELECT rowid AS r FROM fal WHERE fal MATCH printf('%50000000s', 'alpha')) AS s1 JOIN (SELECT rowid AS r FROM fal WHERE fal MATCH printf('%50000000s', 'alpha')) AS s2 ON s1.r = s2.r JOIN (SELECT rowid AS r FROM fal WHERE fal MATCH printf('%50000000s', 'alpha')) AS s3 ON s1.r = s3.r ORDER BY s1.r";
        assert_fts5_ids(db, sibling_big, &[], &[1, 2])?;
        // Deferred LIMIT 1.5 inside a 50 MB FTS query must still refund its outer pool before a 100 MB sibling.
        let bad_lim_defer = "SELECT ((0, 1) = (1, (SELECT 1 FROM fal JOIN (SELECT 1 AS k LIMIT 1.5) WHERE fal MATCH printf('%50000000s', 'alpha')))), (SELECT count(*) FROM fal WHERE fal MATCH printf('%50000000s', 'a') AND fal MATCH printf('%50000000s', 'b'))";
        assert_eq!(&*fts_t_str_at(db, bad_lim_defer, 0, 1)?, "0");
        let case_q = "SELECT rowid, CASE WHEN rowid = 1 THEN body ELSE 'skip' END FROM f WHERE f MATCH 'alpha' ORDER BY rowid";
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT f.rowid, f.body FROM f JOIN d ON d.id = f.rowid WHERE f MATCH 'alpha'",
                0,
                1
            )?,
            "alpha"
        );
        assert_eq!(&*fts_t_str_at(db, case_q, 0, 1)?, "alpha");
        assert_eq!(&*fts_t_str_at(db, case_q, 1, 1)?, "skip");
        // Aggregate + LIMIT 1 must not truncate MATCH hits before aggregation.
        assert_fts5_error_cases(
            db,
            &[
                (
                    Str::lit("SELECT rowid FROM f WHERE f MATCH 'alpha' AND body IS NULL"),
                    Fts5ErrorKind::Corrupt,
                ),
                (
                    Str::lit("SELECT rowid FROM f WHERE f MATCH 'alpha' AND body = 'nope'"),
                    Fts5ErrorKind::Corrupt,
                ),
                (
                    Str::lit("SELECT count(body) FROM f WHERE f MATCH 'alpha' LIMIT 1"),
                    Fts5ErrorKind::Corrupt,
                ),
            ],
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'alpha' LIMIT 1")?,
            2
        );
        // LEFT JOIN NULL-extended row does not trigger Corrupt; matching drifted row 2 does.
        fts_t_exec(db, "INSERT INTO d VALUES(99, 'other')")?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM d LEFT JOIN f ON f.rowid = d.id AND f MATCH 'alpha'"
            )?,
            2
        );
        assert_fts5_ids(
            db,
            "SELECT d.id FROM d LEFT JOIN f ON f.rowid = d.id AND f MATCH 'alpha' WHERE f.body IS NULL",
            &[],
            &[99],
        )?;
        fts_t_exec(
            db,
            "CREATE TABLE probe(id INTEGER PRIMARY KEY); INSERT INTO probe VALUES(2), (99);",
        )?;
        assert_fts5_error(
            db,
            "SELECT probe.id, f.body FROM probe LEFT JOIN f ON f.rowid = probe.id AND f MATCH 'alpha'",
            Fts5ErrorKind::Corrupt,
        );
        // Correlated EXISTS referencing drifted column fails Corrupt; uncorrelated EXISTS does not.
        fts_t_exec(
            db,
            "CREATE TABLE tags(v TEXT); INSERT INTO tags VALUES('alpha');",
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'alpha' AND EXISTS(SELECT 1 FROM tags WHERE tags.v = 'alpha') ORDER BY rowid",
            &[],
            &[1, 2],
        )?;
        assert_fts5_error(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'alpha' AND EXISTS(SELECT 1 FROM tags WHERE tags.v = f.body)",
            Fts5ErrorKind::Corrupt,
        );
        // Non-rowid-alias content_rowid: full scan filters like BETWEEN i64.MIN AND i64.MAX; MATCH respects affinity/collation.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TABLE cb(k BLOB, body TEXT); INSERT INTO cb VALUES(NULL, 'hello'), ('abc', 'hello'), (X'01', 'hello'), (2.0, 'r2'), (2.5, 'r25'), ('4', 't4'), (5, 'i5');",
                ),
                Str::lit(
                    "CREATE VIRTUAL TABLE fb USING fts5(body, content='cb', content_rowid='k')",
                ),
                Str::lit(
                    "INSERT INTO fb(rowid, body) VALUES(2, 'hello'), (4, 'hello'), (5, 'hello')",
                ),
                Str::lit(
                    "CREATE TABLE ct(k TEXT, body TEXT); INSERT INTO ct VALUES(NULL, 'x'), ('abc', 'x'), ('-1', 'x'), ('99', 'x'), ('4', 't4'), ('04', 't04'), (2.0, 'r2');",
                ),
                Str::lit(
                    "CREATE VIRTUAL TABLE ft USING fts5(body, content='ct', content_rowid='k')",
                ),
                Str::lit("INSERT INTO ft(rowid, body) VALUES(2, 'hello'), (4, 'hello')"),
                Str::lit(
                    "CREATE TABLE cr(k TEXT COLLATE RTRIM, body TEXT); INSERT INTO cr VALUES('4  ', 'four');",
                ),
                Str::lit(
                    "CREATE VIRTUAL TABLE fr USING fts5(body, content='cr', content_rowid='k')",
                ),
                Str::lit("INSERT INTO fr(rowid, body) VALUES(4, 'hello')"),
            ],
        )?;
        assert_fts5_ids(db, "SELECT rowid FROM fb ORDER BY rowid", &[], &[2, 2, 5])?;
        assert_fts5_ids(db, "SELECT rowid FROM ft ORDER BY rowid", &[], &[2, 4, 4])?;
        assert_fts5_cells(
            db,
            &[
                (
                    Str::lit("SELECT body FROM fb WHERE fb MATCH 'hello' AND rowid = 2"),
                    0,
                    Str::lit("r2"),
                ),
                (
                    Str::lit("SELECT body FROM fb WHERE fb MATCH 'hello' AND rowid = 5"),
                    0,
                    Str::lit("i5"),
                ),
                (
                    Str::lit("SELECT body FROM ft WHERE ft MATCH 'hello' AND rowid = 4"),
                    0,
                    Str::lit("t4"),
                ),
                (
                    Str::lit("SELECT body FROM fr WHERE fr MATCH 'hello' AND rowid = 4"),
                    0,
                    Str::lit("four"),
                ),
            ],
        )?;
        assert_fts5_error(
            db,
            "SELECT body FROM fb WHERE fb MATCH 'hello' AND rowid = 4",
            Fts5ErrorKind::Corrupt,
        );
        assert_fts5_error(
            db,
            "SELECT body FROM ft WHERE ft MATCH 'hello' AND rowid = 2",
            Fts5ErrorKind::Corrupt,
        );
        // Implicit rowid/_rowid_/oid and hidden rank shadow outer columns on MATCH RHS.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TABLE d2(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO d2 VALUES(1, '1'), (2, '2');",
                ),
                Str::lit(
                    "CREATE VIRTUAL TABLE f2 USING fts5(body, content='d2', content_rowid='id')",
                ),
                Str::lit("INSERT INTO f2(rowid, body) VALUES(1, '1'), (2, '2')"),
                Str::lit(
                    "CREATE TABLE qs(n INT, rank TEXT, q TEXT); INSERT INTO qs VALUES(0, '2', '1');",
                ),
            ],
        )?;
        for sql in (*FTS5_RHS_SHADOW_SQL).iter() {
            assert_fts5_error(db, sql, Fts5ErrorKind::Unsupported);
        }
        fts_t_exec(
            db,
            "UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH qs.rowid)",
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT n FROM qs")?, 1);
        fts_t_exec(
            db,
            "UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH qs.rank)",
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT n FROM qs")?, 1);
        Ok(())
    }
}

#[test]
fn fts5_deleting_missing_or_already_deleted_rowid_fails_corrupt_without_mutating_stats()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_missing_del.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT)"),
                Str::lit(
                    "CREATE VIRTUAL TABLE ft USING fts5(a, b, content='t', content_rowid='id')",
                ),
                Str::lit("INSERT INTO ft(rowid, a, b) VALUES(1, 'hello world', 'one')"),
                Str::lit("INSERT INTO ft(rowid, a, b) VALUES(2, 'foo bar', 'two')"),
            ],
        )?;
        let stats0 = fts5_read_shadow_stats(db, "ft")?;
        assert_fts5_error(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 99, 'hello', 'one')",
            Fts5ErrorKind::Corrupt,
        );
        assert_fts5_shadow_stats(db, "ft", &stats0)?;
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'hello'", &[], &[1])?;
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'foo'", &[], &[2])?;
        fts_t_exec(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 2, 'foo bar', 'two')",
        )?;
        let stats1 = fts5_read_shadow_stats(db, "ft")?;
        assert_eq!(stats1.doc_count, 1);
        // Deleting rowid 2 a second time while rowid 1 remains must fail Corrupt untouched.
        assert_fts5_error(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 2, 'foo bar', 'two')",
            Fts5ErrorKind::Corrupt,
        );
        assert_fts5_shadow_stats(db, "ft", &stats1)?;
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'hello'", &[], &[1])?;
        fts_t_exec(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 1, 'hello world', 'one')",
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?, 0);
        assert_fts5_error(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 1, 'hello world', 'one')",
            Fts5ErrorKind::Corrupt,
        );
        Ok(())
    }
}

#[test]
fn fts5_duplicate_rowid_insert_fails_constraint_and_conflict_clauses_fail_unsupported() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_dup_rowid.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, body TEXT)"),
                Str::lit(
                    "CREATE VIRTUAL TABLE ft USING fts5(body, content='t', content_rowid='id')",
                ),
                Str::lit("INSERT INTO t VALUES(1, 'alpha beta')"),
                Str::lit("INSERT INTO ft(rowid, body) VALUES(1, 'alpha beta')"),
            ],
        )?;
        let stats0 = fts5_read_shadow_stats(db, "ft")?;
        let doc0 = fts_t_str_at(db, "SELECT hex(sz) FROM ft_docsize WHERE id = 1", 0, 0)?;
        // Duplicate explicit rowid leaves averages, docsize, and postings untouched.
        assert_fts5_error(
            db,
            "INSERT INTO ft(rowid, body) VALUES(1, 'gamma delta epsilon')",
            Fts5ErrorKind::Constraint,
        );
        assert_fts5_shadow_stats(db, "ft", &stats0)?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(sz) FROM ft_docsize WHERE id = 1", 0, 0)?,
            &*doc0
        );
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'alpha'", &[], &[1])?;
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'gamma'", &[], &[])?;
        // Multi-row insert duplicating a newly inserted rowid in the same statement rolls back cleanly.
        assert_fts5_error(
            db,
            "INSERT INTO ft(rowid, body) VALUES(2, 'one'), (2, 'two')",
            Fts5ErrorKind::Constraint,
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(block) FROM ft_data WHERE id = 1", 0, 0)?,
            &*stats0.avg_hex
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?,
            stats0.doc_count
        );
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'one'", &[], &[])?;
        // Conflict clauses are rejected with Unsupported on both direct inserts and triggers.
        for sql in (*FTS5_CONFLICT_ERROR_SQL).iter() {
            assert_fts5_error(db, sql, Fts5ErrorKind::Unsupported);
        }
        fts_t_exec(
            db,
            "CREATE TABLE trig_src(id INTEGER PRIMARY KEY, body TEXT)",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER ts_ai AFTER INSERT ON trig_src BEGIN INSERT OR IGNORE INTO ft(rowid, body) VALUES(new.id, new.body); END",
        )?;
        assert_fts5_error(
            db,
            "INSERT INTO trig_src VALUES(3, 'zeta')",
            Fts5ErrorKind::Unsupported,
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(block) FROM ft_data WHERE id = 1", 0, 0)?,
            &*stats0.avg_hex
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?,
            stats0.doc_count
        );
        // UPSERT DO UPDATE on the content table synthesizes .Some(.Abort) and still syncs FTS5 via triggers.
        fts_t_exec(
            db,
            "CREATE TRIGGER t_au AFTER UPDATE ON t BEGIN INSERT INTO ft(ft, rowid, body) VALUES('delete', old.id, old.body); INSERT INTO ft(rowid, body) VALUES(new.id, new.body); END",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO t VALUES(1, 'alpha upd') ON CONFLICT(id) DO UPDATE SET body = excluded.body",
        )?;
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'beta'", &[], &[])?;
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'upd'", &[], &[1])?;
        fts5_exec_all(
            db,
            &[
                Str::lit("DROP TRIGGER t_au"),
                Str::lit("UPDATE t SET body = 'alpha beta' WHERE id = 1"),
                Str::lit("INSERT INTO ft(ft, rowid, body) VALUES('delete', 1, 'alpha upd')"),
                Str::lit("INSERT INTO ft(rowid, body) VALUES(1, 'alpha beta')"),
                Str::lit("INSERT INTO ft(ft, rowid, body) VALUES('delete', 1, 'alpha beta')"),
                Str::lit("UPDATE t SET body = 'gamma delta' WHERE id = 1"),
                Str::lit("INSERT INTO ft(rowid, body) VALUES(1, 'gamma delta')"),
            ],
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?, 1);
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'alpha'", &[], &[])?;
        assert_fts5_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'gamma'", &[], &[1])?;
        Ok(())
    }
}

#[test]
fn fts5_contentless_default_content_bearing_and_drop_cleanup() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_modes.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE cl USING fts5(a, b, content='', contentless_delete=0)",
        )?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'cl%'"
            )?,
            5
        );
        fts_t_exec(
            db,
            "INSERT INTO cl(rowid, a, b) VALUES (7, 'hello world', 'beta')",
        )?;
        assert_fts5_ids(db, "SELECT rowid FROM cl ORDER BY rowid", &[], &[7])?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM cl WHERE rowid = 7", 0, 0)?,
            "<NULL>"
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT b FROM cl WHERE cl MATCH 'hello'", 0, 0)?,
            "<NULL>"
        );
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM cl WHERE rowid = 999")?,
            0
        );
        assert_fts5_error(db, "DELETE FROM cl WHERE rowid = 7", Fts5ErrorKind::Sql);
        fts_t_exec(
            db,
            "INSERT INTO cl(cl, rowid, a, b) VALUES ('delete', 7, 'hello world', 'beta')",
        )?;
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM cl WHERE cl MATCH 'hello'")?,
            0
        );
        assert_eq!(fts5_row_count(db, "SELECT rowid FROM cl")?, 0);
        fts_t_exec(db, "DROP TABLE cl")?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'cl%'"
            )?,
            0
        );
        fts_t_exec(db, "CREATE VIRTUAL TABLE df USING fts5(a, b)")?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'df%'"
            )?,
            6
        );
        assert_fts5_error(db, "DROP TABLE df_content", Fts5ErrorKind::Unsupported);
        assert_fts5_error(db, "DELETE FROM df_content", Fts5ErrorKind::Unsupported);
        fts_t_exec(
            db,
            "INSERT INTO df(rowid, a, b) VALUES (5, 'alpha beta', 'one')",
        )?;
        fts_t_exec(db, "INSERT INTO df(a, b) VALUES ('gamma alpha', 'two')")?;
        assert_fts5_error(
            db,
            "INSERT INTO df(rowid, a, b) VALUES (5, 'dup', 'x')",
            Fts5ErrorKind::Constraint,
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM df WHERE rowid = 5", 0, 0)?,
            "alpha beta"
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT b FROM df WHERE rowid = 6", 0, 0)?,
            "two"
        );
        assert_fts5_ids(
            db,
            "SELECT rowid FROM df WHERE df MATCH 'alpha' ORDER BY rowid",
            &[],
            &[5, 6],
        )?;
        assert_fts5_error(
            db,
            "INSERT INTO df(df, rowid, a, b) VALUES ('delete', 5, 'alpha beta', 'one')",
            Fts5ErrorKind::Sql,
        );
        fts_t_exec(db, "DELETE FROM df WHERE rowid = 5")?;
        assert_fts5_ids(db, "SELECT rowid FROM df WHERE df MATCH 'alpha'", &[], &[6])?;
        assert_eq!(fts5_row_count(db, "SELECT rowid FROM df")?, 1);
        fts_t_exec(db, "DELETE FROM df WHERE rowid = 999")?;
        assert_eq!(b10e_read_i64(db, "SELECT changes()")?, 0);
        fts_t_exec(db, "DROP TABLE df")?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'df%'"
            )?,
            0
        );
        Ok(())
    }
}

#[test]
fn fts5_contentless_delete_1_v2_tombstones_edge_rowids_rehash_compaction_and_subqueries()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_cd.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE s USING fts5(a, b, content='', contentless_delete=1, tokenize='porter unicode61 remove_diacritics 2')",
        )?;
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT lower(hex(block)) FROM s_data WHERE id = 10",
                0,
                0
            )?,
            "00000000ff000001000000"
        );
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM s WHERE rowid = 0")?,
            0
        );
        assert_fts5_error(
            db,
            "INSERT INTO s(s, rowid, a, b) VALUES ('delete', 1, 'x', 'y')",
            Fts5ErrorKind::Sql,
        );
        assert_fts5_error(
            db,
            "UPDATE s SET a = 'x' WHERE rowid = 1",
            Fts5ErrorKind::Unsupported,
        );
        fts5_exec_all(
            db,
            &[
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (1, 'running cats', 'café')"),
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (2, '', '')"),
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (3, 'dogs', 'ǖ')"),
            ],
        )?;
        assert_fts5_ids(db, "SELECT rowid FROM s WHERE s MATCH 'run'", &[], &[1])?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM s WHERE s MATCH 'cat'", 0, 0)?,
            "<NULL>"
        );
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 1")?;
        assert_eq!(b10e_read_i64(db, "SELECT changes()")?, 1);
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'run'")?,
            0
        );
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 999")?;
        assert_eq!(b10e_read_i64(db, "SELECT changes()")?, 0);
        fts_t_exec(
            db,
            "INSERT INTO s(rowid, a, b) VALUES (1, 'phoenix', 'tea')",
        )?;
        assert_fts5_ids(db, "SELECT rowid FROM s WHERE s MATCH 'phoenix'", &[], &[1])?;
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'cat'")?,
            0
        );
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 2")?;
        assert_fts5_ids(db, "SELECT rowid FROM s WHERE s MATCH 'u'", &[], &[3])?;
        fts5_exec_all(
            db,
            &[
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (0, 'zero', '')"),
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (-5, 'negative', '')"),
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (5000000000, 'huge', '')"),
                Str::lit("DELETE FROM s WHERE rowid = 0"),
                Str::lit("DELETE FROM s WHERE rowid = -5"),
                Str::lit("DELETE FROM s WHERE rowid = 5000000000"),
            ],
        )?;
        for &term in ["zero", "negat", "huge"].iter() {
            assert_eq!(
                fts5_row_count(
                    db,
                    &Str::from(format!("SELECT rowid FROM s WHERE s MATCH '{term}'"))
                )?,
                0
            );
        }
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE doc(id INTEGER PRIMARY KEY, sid TEXT)"),
                Str::lit("INSERT INTO doc VALUES (10, 'd10'), (11, 'd11')"),
                Str::lit(
                    "INSERT INTO s(rowid, a, b) VALUES (10, 'subqten', ''), (11, 'subqeleven', '')",
                ),
                Str::lit("DELETE FROM s WHERE rowid = (SELECT id FROM doc WHERE sid = 'missing')"),
            ],
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT changes()")?, 0);
        fts_t_exec(
            db,
            "BEGIN; DELETE FROM s WHERE rowid = (SELECT id FROM doc WHERE sid = 'd10'); ROLLBACK;",
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM s WHERE s MATCH 'subqten'",
            &[],
            &[10],
        )?;
        fts_t_exec(
            db,
            "DELETE FROM s WHERE rowid IN (SELECT id FROM doc WHERE sid IN ('d10', 'd11'))",
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT changes()")?, 2);
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'subqten'")?,
            0
        );
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'subqeleven'")?,
            0
        );
        let _ = db.exec_params(
            "INSERT INTO s(s, rank) VALUES ('pgsz', ?1)",
            &[OwnedVal::Int(FTS5_SMALL_PGSZ)],
        )?;
        for i in 100u64..140 {
            fts_t_exec(
                db,
                &Str::from(format!(
                    "INSERT INTO s(rowid, a, b) VALUES ({i}, 'commonitem tok{i}', 'v')"
                )),
            )?;
        }
        for j in 100u64..130 {
            fts_t_exec(db, &Str::from(format!("DELETE FROM s WHERE rowid = {j}")))?;
        }
        for k in 140u64..160 {
            fts_t_exec(
                db,
                &Str::from(format!(
                    "INSERT INTO s(rowid, a, b) VALUES ({k}, 'commonitem tok{k}', 'v')"
                )),
            )?;
        }
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'commonitem'")?,
            30
        );
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'tok105'")?,
            0
        );
        assert_fts5_ids(
            db,
            "SELECT rowid FROM s WHERE s MATCH 'tok135'",
            &[],
            &[135],
        )?;
        fts_t_exec(db, "DELETE FROM s WHERE rowid >= 130")?;
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'commonitem'")?,
            0
        );
        Ok(())
    }
}

#[test]
fn fts5_trigger_when_exists_and_delete_from_fts_with_new_old_subqueries() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_trig.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE parent(id TEXT PRIMARY KEY, ready INT NOT NULL)"),
                Str::lit(
                    "CREATE TABLE child(id TEXT PRIMARY KEY, pid TEXT NOT NULL, body TEXT NOT NULL)",
                ),
                Str::lit("CREATE TABLE doc(id INTEGER PRIMARY KEY, sid TEXT NOT NULL UNIQUE)"),
                Str::lit(
                    "CREATE VIRTUAL TABLE idx USING fts5(body, content='', contentless_delete=1, tokenize='porter unicode61 remove_diacritics 2')",
                ),
                Str::lit(
                    "CREATE TRIGGER ch_ai AFTER INSERT ON child WHEN EXISTS (SELECT 1 FROM parent AS p WHERE p.id = NEW.pid AND p.ready = 1) BEGIN DELETE FROM idx WHERE rowid = (SELECT id FROM doc WHERE sid = NEW.id); DELETE FROM doc WHERE sid = NEW.id; INSERT INTO doc(sid) VALUES (NEW.id); INSERT INTO idx(rowid, body) SELECT id, NEW.body FROM doc WHERE sid = NEW.id; END",
                ),
                Str::lit(
                    "CREATE TRIGGER ch_au AFTER UPDATE OF body ON child WHEN EXISTS (SELECT 1 FROM parent AS p WHERE p.id = NEW.pid AND p.ready = 1) BEGIN DELETE FROM idx WHERE rowid = (SELECT id FROM doc WHERE sid = NEW.id); DELETE FROM doc WHERE sid = NEW.id; INSERT INTO doc(sid) VALUES (NEW.id); INSERT INTO idx(rowid, body) SELECT id, NEW.body FROM doc WHERE sid = NEW.id; END",
                ),
                Str::lit(
                    "CREATE TRIGGER ch_ad AFTER DELETE ON child WHEN EXISTS (SELECT 1 FROM parent AS p WHERE p.id = OLD.pid) BEGIN DELETE FROM idx WHERE rowid = (SELECT id FROM doc WHERE sid = OLD.id); DELETE FROM doc WHERE sid = OLD.id; END",
                ),
                Str::lit("INSERT INTO parent VALUES ('p0', 0), ('p1', 1)"),
                Str::lit("INSERT INTO child VALUES ('c0', 'p0', 'ignored')"),
            ],
        )?;
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'ignor'")?,
            0
        );
        fts_t_exec(
            db,
            "INSERT INTO child VALUES ('c1', 'p1', 'running café ǖ')",
        )?;
        for &term in ["run", "cafe", "u"].iter() {
            assert_eq!(
                fts5_row_count(
                    db,
                    &Str::from(format!("SELECT rowid FROM idx WHERE idx MATCH '{term}'"))
                )?,
                1
            );
        }
        fts_t_exec(
            db,
            "UPDATE child SET body = 'updated phoenix' WHERE id = 'c1'",
        )?;
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'run'")?,
            0
        );
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'phoenix'")?,
            1
        );
        fts_t_exec(db, "DELETE FROM child WHERE id = 'c1'")?;
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'phoenix'")?,
            0
        );
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM doc")?, 0);
        Ok(())
    }
}

#[test]
fn fts5_real_rowid_bounds_hidden_column_delete_and_non_external_content_rowid() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_rowid_bounds.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Exact-integer REAL and decimal-text rowid = / IS predicates on default and contentless_delete=1 tables.
        fts_t_exec(db, "CREATE VIRTUAL TABLE df USING fts5(x)")?;
        fts_t_exec(
            db,
            "INSERT INTO df(rowid, x) VALUES (-9223372036854775808, 'min'), (0, 'zero'), (1, 'one')",
        )?;
        for (sql, want) in (*FTS5_REAL_ROWID_CASES).iter() {
            assert_fts5_ids(db, sql, &[], &[*want])?;
        }
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM df WHERE rowid = 1.5")?,
            0
        );
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE cd_b USING fts5(x, content='', contentless_delete=1)",
        )?;
        fts_t_exec(db, "INSERT INTO cd_b(rowid, x) VALUES (1, 'one')")?;
        assert_fts5_ids(db, "SELECT rowid FROM cd_b WHERE rowid = 1.0", &[], &[1])?;
        // DELETE reading hidden FTS command or rank column fails Unsupported (never fabricates NULL).
        assert_fts5_error(
            db,
            "DELETE FROM df WHERE df IS NULL",
            Fts5ErrorKind::Unsupported,
        );
        assert_fts5_error(
            db,
            "DELETE FROM df WHERE rank IS NULL",
            Fts5ErrorKind::Unsupported,
        );
        assert_eq!(fts5_row_count(db, "SELECT rowid FROM df")?, 3);
        fts_t_exec(db, "DELETE FROM df WHERE rowid = 1")?;
        assert_eq!(fts5_row_count(db, "SELECT rowid FROM df")?, 2);
        // Non-id/rowid content_rowid is rejected on non-external FTS5 tables.
        assert_fts5_error_cases(
            db,
            &[
                (
                    Str::lit("CREATE VIRTUAL TABLE bad_cr1 USING fts5(x, content_rowid='c0')"),
                    Fts5ErrorKind::Unsupported,
                ),
                (
                    Str::lit(
                        "CREATE VIRTUAL TABLE bad_cr2 USING fts5(x, content='', content_rowid='c0')",
                    ),
                    Fts5ErrorKind::Unsupported,
                ),
                (
                    Str::lit("CREATE VIRTUAL TABLE bad_cr3 USING fts5(x, content_rowid='')"),
                    Fts5ErrorKind::Unsupported,
                ),
            ],
        );
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE ok_cr USING fts5(x, content_rowid='id')",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE ok_cr2 USING fts5(x, content='', content_rowid='rowid')",
        )?;
        Ok(())
    }
}

#[test]
fn fts5_trigger_subquery_affinity_new_old_scope_retained_limits_and_compound_order_by() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_trig_scope.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Trigger subqueries require explicit NEW./OLD. qualifier, reject main.new.*,
        // and use Affinity.None for non-rowid columns (Affinity.Integer for INTEGER PRIMARY KEY).
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, n INT, s TEXT, r REAL, b INT)"),
                Str::lit("CREATE TABLE u(x INT)"),
                Str::lit("CREATE TABLE log(tag TEXT)"),
                Str::lit("INSERT INTO u VALUES (1)"),
                Str::lit(
                    "CREATE TRIGGER tr_aff_n AFTER INSERT ON t WHEN EXISTS (SELECT 1 WHERE NEW.n = '1') BEGIN INSERT INTO log VALUES ('bad_n'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_aff_s AFTER INSERT ON t WHEN EXISTS (SELECT 1 WHERE NEW.s = 1) BEGIN INSERT INTO log VALUES ('bad_s'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_aff_id AFTER INSERT ON t WHEN EXISTS (SELECT 1 WHERE NEW.id = '7') BEGIN INSERT INTO log VALUES ('ok_id'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_alias AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM u AS old WHERE old.x = NEW.n) BEGIN INSERT INTO log VALUES ('ok_alias'); END",
                ),
                Str::lit("INSERT INTO t VALUES (7, 1, '1', 1, 2)"),
            ],
        )?;
        assert_eq!(
            fts5_row_count(db, "SELECT tag FROM log WHERE tag LIKE 'bad%'")?,
            0
        );
        assert_fts5_tag_counts(
            db,
            "log",
            &[(Str::lit("ok_id"), 1), (Str::lit("ok_alias"), 1)],
        )?;
        // REAL promotion for OLD.r stored as integer.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_real AFTER DELETE ON t WHEN EXISTS (SELECT 1 WHERE typeof(OLD.r) = 'real') BEGIN INSERT INTO log VALUES ('ok_real'); END",
        )?;
        fts_t_exec(db, "DELETE FROM t WHERE id = 7")?;
        assert_fts5_tag_counts(db, "log", &[(Str::lit("ok_real"), 1)])?;
        // Unqualified owner column and main.new.* fail closed, never silently binding to NEW.
        assert_fts5_trigger_error(
            db,
            "tr_unqual",
            "CREATE TRIGGER tr_unqual AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM u WHERE u.x = NEW.n AND b = 2) BEGIN INSERT INTO log VALUES ('unqual'); END",
            "INSERT INTO t VALUES (8, 1, '1', 1.0, 2)",
            Fts5ErrorKind::NotFound,
        )?;
        assert_fts5_trigger_error(
            db,
            "tr_main_new",
            "CREATE TRIGGER tr_main_new AFTER INSERT ON t WHEN EXISTS (SELECT 1 WHERE NEW.n = 1 AND main.new.b = 2) BEGIN INSERT INTO log VALUES ('main_new'); END",
            "INSERT INTO t VALUES (9, 1, '1', 1.0, 2)",
            Fts5ErrorKind::NotFound,
        )?;
        // Bind variables or invalid SQL inside WHEN/DELETE subqueries fail at CREATE TRIGGER time.
        for sql in (*FTS5_BAD_TRIGGER_SQL).iter() {
            assert_fts5_error(db, sql, Fts5ErrorKind::Any);
        }
        // Aliased/unused CTE named `new`, column-level alias shadowing, AFTER UPDATE shadowing, and nested EXISTS.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TRIGGER tr_cte_new AFTER INSERT ON t WHEN EXISTS (WITH new AS (SELECT 1 AS k) SELECT 1 FROM new AS c WHERE c.k = NEW.n) BEGIN INSERT INTO log VALUES ('cte_new'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_cte_unused AFTER INSERT ON t WHEN EXISTS (WITH new AS (SELECT 1 AS k) SELECT 1 WHERE NEW.n = 1) BEGIN INSERT INTO log VALUES ('cte_unused'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_col_fall AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM u AS new WHERE new.n = 1 AND new.x = 1) BEGIN INSERT INTO log VALUES ('col_fall'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_nested_rowid AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM u WHERE NEW.n = 1 AND EXISTS (SELECT 1 WHERE NEW.n = 1)) BEGIN INSERT INTO log VALUES ('nested_rowid'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_upd_alias AFTER UPDATE ON t WHEN EXISTS (SELECT 1 FROM u AS old WHERE old.x = NEW.n) BEGIN INSERT INTO log VALUES ('upd_alias'); END",
                ),
                Str::lit("INSERT INTO t VALUES (10, 1, 'a', 1.0, 2)"),
                Str::lit("UPDATE t SET b = 3 WHERE id = 10"),
            ],
        )?;
        assert_fts5_tag_counts(
            db,
            "log",
            &[
                (Str::lit("cte_new"), 1),
                (Str::lit("cte_unused"), 1),
                (Str::lit("col_fall"), 1),
                (Str::lit("nested_rowid"), 1),
                (Str::lit("upd_alias"), 1),
            ],
        )?;
        fts_t_exec(
            db,
            "DROP TRIGGER tr_cte_new; DROP TRIGGER tr_cte_unused; DROP TRIGGER tr_col_fall; DROP TRIGGER tr_nested_rowid; DROP TRIGGER tr_upd_alias",
        )?;
        assert_fts5_trigger_error(
            db,
            "tr_nested_main",
            "CREATE TRIGGER tr_nested_main AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM u WHERE NEW.n = 1 AND EXISTS (SELECT 1 FROM u AS v WHERE main.new.b = 2)) BEGIN INSERT INTO log VALUES ('bad'); END",
            "INSERT INTO t VALUES (11, 1, 'a', 1.0, 2)",
            Fts5ErrorKind::NotFound,
        )?;
        // Nested trigger NEW./OLD. binds before enclosing AS new/AS old aliases (matching SQLite resolve.c).
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE u_sh(x INT); INSERT INTO u_sh VALUES (10);"),
                Str::lit("CREATE TABLE u_sh2(x INT); INSERT INTO u_sh2 VALUES (20);"),
                Str::lit("CREATE TABLE t_sh(id INT, x INT, n INT);"),
                Str::lit("CREATE TABLE log_sh(tag TEXT);"),
                Str::lit(
                    "CREATE TRIGGER tr_sh_ok AFTER INSERT ON t_sh WHEN EXISTS (SELECT 1 FROM u_sh AS new WHERE (SELECT new.x) = 999) BEGIN INSERT INTO log_sh VALUES ('ok'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_sh_no AFTER INSERT ON t_sh WHEN EXISTS (SELECT 1 FROM u_sh AS new WHERE (SELECT new.x) = 10) BEGIN INSERT INTO log_sh VALUES ('bad'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_sh_in AFTER INSERT ON t_sh WHEN EXISTS (SELECT 1 FROM u_sh AS new WHERE EXISTS (SELECT 1 FROM u_sh2 AS new WHERE new.x = 20)) BEGIN INSERT INTO log_sh VALUES ('in'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_sh_fall AFTER INSERT ON t_sh WHEN EXISTS (SELECT 1 FROM u_sh AS new WHERE EXISTS (SELECT 1 WHERE new.n = 7)) BEGIN INSERT INTO log_sh VALUES ('fall'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_sh_u2 AFTER INSERT ON t_sh WHEN EXISTS (SELECT 1 FROM u_sh AS new WHERE EXISTS (SELECT 1 FROM u_sh2 WHERE new.x = 999)) BEGIN INSERT INTO log_sh VALUES ('u2'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_sh_upd AFTER UPDATE ON t_sh WHEN EXISTS (SELECT 1 FROM (SELECT NEW.n AS a) AS old WHERE old.a = 8) BEGIN INSERT INTO log_sh VALUES ('upd'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_sh_upd_cte AFTER UPDATE ON t_sh WHEN EXISTS (WITH old AS (SELECT NEW.n AS a) SELECT 1 FROM old WHERE old.a = 8) BEGIN INSERT INTO log_sh VALUES ('upd_cte'); END",
                ),
                Str::lit("INSERT INTO t_sh VALUES (1, 999, 7)"),
                Str::lit("UPDATE t_sh SET n = 8 WHERE id = 1"),
            ],
        )?;
        assert_fts5_tag_counts(
            db,
            "log_sh",
            &[
                (Str::lit("ok"), 1),
                (Str::lit("bad"), 0),
                (Str::lit("in"), 1),
                (Str::lit("fall"), 1),
                (Str::lit("u2"), 1),
                (Str::lit("upd"), 1),
                (Str::lit("upd_cte"), 1),
            ],
        )?;
        // Decorrelated v.x = new.x inside u_sh AS new fails closed (Unsupported), never binding to u_sh.x.
        assert_fts5_trigger_error(
            db,
            "tr_sh_dec",
            "CREATE TRIGGER tr_sh_dec AFTER INSERT ON t_sh BEGIN DELETE FROM log_sh WHERE EXISTS (SELECT 1 FROM u_sh AS new WHERE EXISTS (SELECT 1 FROM u_sh AS v WHERE v.x = new.x)); END",
            "INSERT INTO t_sh VALUES (2, 999, 7)",
            Fts5ErrorKind::Unsupported,
        )?;
        // Shared 128-statement cap across sibling WHEN subqueries.
        let mut many_when = Str::with_capacity(3072);
        many_when.push_str("CREATE TRIGGER tr_many AFTER INSERT ON t_sh WHEN ");
        for wi in 0..=FTS5_STATEMENT_CAP {
            if wi > 0 {
                many_when.push_str(" AND ");
            }
            many_when.push_str("EXISTS (SELECT 1)");
        }
        many_when.push_str(" BEGIN SELECT 1; END");
        assert_fts5_error(db, &many_when, Fts5ErrorKind::ResourceLimit);
        // Shadowed trigger qualifier still rejects unqualified outer refs (quoted "true" and HAVING alias).
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TABLE u_truth(\"true\" INT, x INT); INSERT INTO u_truth VALUES (0, 1);",
                ),
                Str::lit("CREATE TABLE t_r4(x INT);"),
                Str::lit("CREATE TABLE log_r4(tag TEXT);"),
            ],
        )?;
        assert_fts5_trigger_error(
            db,
            "tr_truth",
            "CREATE TRIGGER tr_truth AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_truth AS new WHERE (SELECT new.x WHERE true) = 999) BEGIN INSERT INTO log_r4 VALUES ('bad'); END",
            "INSERT INTO t_r4 VALUES (999)",
            Fts5ErrorKind::Unsupported,
        )?;
        assert_fts5_trigger_error(
            db,
            "tr_r4_alias",
            "CREATE TRIGGER tr_r4_alias AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 AS a FROM u_truth AS new GROUP BY x HAVING (SELECT new.x WHERE a = 1) = 999) BEGIN INSERT INTO log_r4 VALUES ('bad'); END",
            "INSERT INTO t_r4 VALUES (999)",
            Fts5ErrorKind::Unsupported,
        )?;
        // Trigger NEW./OLD. rowid beats implicit local rowid; explicit local rowid wins.
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE u_imp(x INT); INSERT INTO u_imp(rowid, x) VALUES (90, 2);"),
                Str::lit(
                    "CREATE TABLE u_ipk(id INTEGER PRIMARY KEY, x INT); INSERT INTO u_ipk VALUES (90, 2);",
                ),
                Str::lit("CREATE TABLE u_exp(rowid INT, x INT); INSERT INTO u_exp VALUES (90, 2);"),
                Str::lit(
                    "CREATE TRIGGER tr_imp_new AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_imp AS new WHERE new.rowid = 77 AND new.x = 2) BEGIN INSERT INTO log_r4 VALUES ('imp_new'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_imp_u AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_imp AS new WHERE new.rowid = 90) BEGIN INSERT INTO log_r4 VALUES ('imp_u'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_imp_oid AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_imp AS new WHERE new.oid = 77 AND new._rowid_ = 77) BEGIN INSERT INTO log_r4 VALUES ('imp_oid'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_ipk_new AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_ipk AS new WHERE new.rowid = 77) BEGIN INSERT INTO log_r4 VALUES ('ipk_new'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_exp_u AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_exp AS new WHERE new.rowid = 90 AND new._rowid_ = 77) BEGIN INSERT INTO log_r4 VALUES ('exp_u'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_exp_new AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_exp AS new WHERE new.rowid = 77) BEGIN INSERT INTO log_r4 VALUES ('exp_new'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_dup_imp AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_imp AS new, u_imp AS new WHERE new.rowid = 77) BEGIN INSERT INTO log_r4 VALUES ('dup_imp'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_imp_old AFTER DELETE ON t_r4 WHEN EXISTS (SELECT 1 FROM u_imp AS old WHERE old.rowid = 77) BEGIN INSERT INTO log_r4 VALUES ('imp_old'); END",
                ),
                Str::lit("INSERT INTO t_r4(rowid, x) VALUES (77, 4);"),
                Str::lit("DELETE FROM t_r4;"),
            ],
        )?;
        assert_fts5_tag_counts(
            db,
            "log_r4",
            &[
                (Str::lit("imp_new"), 1),
                (Str::lit("imp_u"), 0),
                (Str::lit("imp_oid"), 1),
                (Str::lit("ipk_new"), 1),
                (Str::lit("exp_u"), 1),
                (Str::lit("exp_new"), 0),
                (Str::lit("dup_imp"), 1),
                (Str::lit("imp_old"), 1),
            ],
        )?;
        // WITHOUT ROWID trigger target + local implicit rowid reports Ambiguous (matching SQLite).
        fts_t_exec(db, "CREATE TABLE t_wr(x INT PRIMARY KEY) WITHOUT ROWID;")?;
        assert_fts5_trigger_error(
            db,
            "tr_wr_amb",
            "CREATE TRIGGER tr_wr_amb AFTER INSERT ON t_wr WHEN EXISTS (SELECT 1 FROM u_imp AS new WHERE new.rowid = 90) BEGIN INSERT INTO log_r4 VALUES ('wr'); END",
            "INSERT INTO t_wr VALUES (4)",
            Fts5ErrorKind::Ambiguous,
        )?;
        // Aliased derived column matching an unreferenced owner column is not marked used on INSERT/DELETE.
        fts_t_exec(db, "CREATE TABLE t_sel(a INT, big TEXT);")?;
        let Some(cat_sel) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let schema_sel = cat_sel.schema.clone();
        let Some(sel_ti) = schema_sel.table_index("t_sel") else {
            return Err(Error::Corrupt.into());
        };
        let sel_tbl = schema_sel.tables[sel_ti as usize].clone();
        let (ins_side, ins_used) = trigger_sub_outer_side(
            &mut db.session.pager,
            &schema_sel,
            &sel_tbl,
            "SELECT 1 FROM (SELECT NEW.a AS big) AS new WHERE new.big = 1",
            RowVerb::Insert,
        )?;
        assert_eq!(ins_side, 1);
        assert_eq!(ins_used.len() as u64, 2);
        assert!(ins_used[0]);
        assert!(!ins_used[1]);
        let (del_side, del_used) = trigger_sub_outer_side(
            &mut db.session.pager,
            &schema_sel,
            &sel_tbl,
            "SELECT 1 FROM (SELECT OLD.a AS big) AS old WHERE old.big = 1",
            RowVerb::Delete,
        )?;
        assert_eq!(del_side, 2);
        assert_eq!(del_used.len() as u64, 2);
        assert!(del_used[0]);
        assert!(!del_used[1]);
        // trigger_outer_scope rejects > MAX_RETAINED / 4 before cloning (skipping unreferenced columns),
        // and run_query charges the 4x baseline plus each nested OuterScope clone and refunds on exit.
        let over_row: Option<WriteRow> = Some(WriteRow {
            id: 1,
            vals: vec![
                OwnedVal::Int(1),
                OwnedVal::Blob(vec![0x42; (MAX_RETAINED / 4 + 1) as usize]),
            ],
        });
        assert!(matches!(
            trigger_outer_scope(&sel_tbl, 1, &over_row, &[true, true]),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            trigger_outer_scope(&sel_tbl, 1, &over_row, &[true, false]),
            Ok(Some(_))
        ));
        let outer_1m = OuterScope {
            name: Str::lit("new"),
            cols: sel_tbl.cols.clone(),
            vals: vec![
                OwnedVal::Int(1),
                OwnedVal::Blob(vec![0x41; FTS5_ONE_MIB as usize]),
            ],
            rowid: 1,
            without_rowid: false,
            require_qualifier: true,
            rowid_null: false,
            depth: 0,
            rowid_alias: None,
            from_main: true,
            parent_cols: Vec::new(),
            track_table: None,
            track_aliased: false,
            track_cols: Vec::new(),
        };
        for (sql, mult, extra, outcome) in (*FTS5_OUTER_SCOPE_CASES).iter() {
            let retained = MAX_RETAINED - FTS5_ONE_MIB * *mult + *extra;
            assert_fts5_outer_scope_case(
                &mut db.session.pager,
                sql,
                &schema_sel,
                &outer_1m,
                retained,
                *outcome,
            )?;
        }
        // Compound ORDER BY ignores implicit local rowid for NEW./OLD., keeping main.new.rowid local.
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE u_ca(y INT); INSERT INTO u_ca(rowid, y) VALUES (1, 999);"),
                Str::lit("CREATE TABLE u_ce(x INT, rowid INT); INSERT INTO u_ce VALUES (500, 2);"),
                Str::lit("CREATE TABLE u_cn(x INT); INSERT INTO u_cn VALUES (500);"),
                Str::lit("CREATE TABLE t_r5(x INT);"),
                Str::lit("CREATE TABLE log_r5(tag TEXT);"),
                Str::lit(
                    "CREATE TRIGGER tr_cmp_exp AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT rowid AS a, y AS b FROM u_ca AS new UNION ALL SELECT x, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1)) = 2 BEGIN INSERT INTO log_r5 VALUES ('cmp_exp'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_cmp_main AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT rowid AS a, y AS b FROM u_ca AS new WHERE new.x = 4 UNION ALL SELECT x, rowid FROM u_ce AS new ORDER BY main.new.rowid LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('cmp_main'); END",
                ),
                Str::lit("CREATE VIRTUAL TABLE ft_r5 USING fts5(body);"),
                Str::lit("INSERT INTO ft_r5(rowid, body) VALUES (90, '77');"),
                Str::lit(
                    "CREATE TRIGGER tr_fts_rid AFTER INSERT ON t_r5 WHEN EXISTS (SELECT 1 FROM ft_r5 AS new WHERE new.rowid = 77) BEGIN INSERT INTO log_r5 VALUES ('fts_rid'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_fts_match AFTER INSERT ON t_r5 WHEN EXISTS (SELECT 1 FROM ft_r5 AS new WHERE new.body MATCH new.rowid) BEGIN INSERT INTO log_r5 VALUES ('fts_match'); END",
                ),
                Str::lit("INSERT INTO t_r5(rowid, x) VALUES (77, 4);"),
            ],
        )?;
        assert_fts5_tag_counts(
            db,
            "log_r5",
            &[
                (Str::lit("cmp_exp"), 1),
                (Str::lit("cmp_main"), 1),
                (Str::lit("fts_rid"), 1),
                (Str::lit("fts_match"), 1),
            ],
        )?;
        assert_fts5_trigger_error(
            db,
            "tr_cmp_bad",
            "CREATE TRIGGER tr_cmp_bad AFTER INSERT ON t_r5 WHEN EXISTS (SELECT rowid FROM u_ca AS new UNION ALL SELECT x FROM u_cn ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
            "INSERT INTO t_r5(rowid, x) VALUES (78, 5)",
            Fts5ErrorKind::Any,
        )?;
        // Trigger-bound arm projections match before later arms; LEFT JOIN MATCH keeps in_main = true.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TRIGGER tr_cmp_trig_rid AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT new.rowid AS a, y AS b FROM u_ca AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('trig_rid'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_cmp_trig_oid AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT new.rowid AS a, y AS b FROM u_ca AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.oid LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('trig_oid'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_cmp_trig_x AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT new.x AS a, y AS b FROM u_ca AS new UNION ALL SELECT 500, x FROM u_ce AS new ORDER BY new.x LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('trig_x'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_cmp_trig_upd AFTER UPDATE ON t_r5 WHEN EXISTS (SELECT x AS a, rowid AS b FROM u_ce AS new UNION ALL SELECT OLD.x, y FROM u_ca ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('trig_upd'); END",
                ),
                Str::lit("CREATE TABLE lh_r6(k INT); INSERT INTO lh_r6 VALUES (1), (90);"),
                Str::lit(
                    "CREATE TRIGGER tr_lj_fts AFTER INSERT ON t_r5 WHEN (SELECT count(*) FROM lh_r6 LEFT JOIN ft_r5 AS new ON lh_r6.k = 90 WHERE new.body MATCH new.rowid) = 1 BEGIN INSERT INTO log_r5 VALUES ('lj_fts'); END",
                ),
                Str::lit("INSERT INTO t_r5(rowid, x) VALUES (76, 4);"),
                Str::lit("UPDATE t_r5 SET x = 9 WHERE rowid = 76;"),
            ],
        )?;
        assert_fts5_tag_counts(
            db,
            "log_r5",
            &[
                (Str::lit("trig_rid"), 1),
                (Str::lit("trig_oid"), 1),
                (Str::lit("trig_x"), 1),
                (Str::lit("trig_upd"), 1),
            ],
        )?;
        fts5_exec_all(
            db,
            &[
                Str::lit("DELETE FROM t_r5 WHERE rowid = 77;"),
                Str::lit("INSERT INTO t_r5(rowid, x) VALUES (77, 4);"),
                Str::lit("CREATE TABLE t_ipk_r6(id INTEGER PRIMARY KEY, x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_ipk_r6 AFTER INSERT ON t_ipk_r6 WHEN (SELECT b FROM (SELECT new.id AS a, y AS b FROM u_ca AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('ipk_r6'); END",
                ),
                Str::lit("INSERT INTO t_ipk_r6 VALUES (77, 4);"),
                Str::lit(
                    "CREATE TRIGGER tr_lj_wr AFTER INSERT ON t_wr WHEN (SELECT count(*) FROM lh_r6 LEFT JOIN ft_r5 AS new ON lh_r6.k = 90 WHERE new.body MATCH '77' AND new.x = 4) = 1 BEGIN INSERT INTO log_r5 VALUES ('lj_wr'); END",
                ),
                Str::lit("INSERT INTO t_wr VALUES (4);"),
            ],
        )?;
        assert_fts5_tag_counts(
            db,
            "log_r5",
            &[
                (Str::lit("lj_fts"), 1),
                (Str::lit("ipk_r6"), 1),
                (Str::lit("lj_wr"), 1),
            ],
        )?;
        // Ambiguous explicit local columns skip the arm; first-arm multi-row VALUES matches rows 1+.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TABLE u_ce2_r7(rowid INT, z INT); INSERT INTO u_ce2_r7 VALUES (3, 888);",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_amb_oid AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT new.oid AS a, 999 AS b FROM u_ce AS new, u_ce2_r7 AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1)) = 2 BEGIN INSERT INTO log_r5 VALUES ('amb_oid'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_amb_ipk AFTER INSERT ON t_ipk_r6 WHEN (SELECT b FROM (SELECT new.id AS a, 999 AS b FROM u_ce AS new, u_ce2_r7 AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1)) = 2 BEGIN INSERT INTO log_r5 VALUES ('amb_ipk'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_val_r7a AFTER INSERT ON t_r5 WHEN (SELECT column2 FROM (VALUES (1, 999), (new.x, 888) UNION ALL SELECT 500, x FROM u_ce AS new ORDER BY new.x LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('val_r7a'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_val_r7b AFTER INSERT ON t_r5 WHEN (SELECT column2 FROM (VALUES (1000, 999), (new.x, 888) UNION ALL SELECT 500, 2 ORDER BY new.x LIMIT 1)) = 888 BEGIN INSERT INTO log_r5 VALUES ('val_r7b'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_upd_mix_r7 AFTER UPDATE ON t_r5 WHEN (SELECT a FROM (SELECT x AS a, rowid AS b FROM u_ce AS new UNION ALL SELECT OLD.x, y FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('upd_mix'); END",
                ),
                Str::lit("DELETE FROM t_r5 WHERE rowid = 75;"),
                Str::lit("INSERT INTO t_r5(rowid, x) VALUES (75, 4);"),
                Str::lit("UPDATE t_r5 SET x = 11 WHERE rowid = 75;"),
                Str::lit("INSERT INTO t_ipk_r6 VALUES (75, 4);"),
            ],
        )?;
        assert_fts5_tag_counts(
            db,
            "log_r5",
            &[
                (Str::lit("amb_oid"), 1),
                (Str::lit("amb_ipk"), 1),
                (Str::lit("val_r7a"), 1),
                (Str::lit("val_r7b"), 1),
                (Str::lit("upd_mix"), 1),
            ],
        )?;
        assert_fts5_trigger_error(
            db,
            "tr_amb_nomatch",
            "CREATE TRIGGER tr_amb_nomatch AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT new.oid AS a, 999 AS b FROM u_ce AS new, u_ce2_r7 AS new UNION ALL SELECT 500, 2 ORDER BY new.rowid LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
            "INSERT INTO t_r5(rowid, x) VALUES (74, 4);",
            Fts5ErrorKind::Any,
        )?;
        assert_fts5_trigger_error(
            db,
            "tr_upd_bad_r7",
            "CREATE TRIGGER tr_upd_bad_r7 AFTER UPDATE ON t_r5 WHEN EXISTS (SELECT OLD.x AS a, rowid AS b FROM u_ca AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
            "UPDATE t_r5 SET x = 12 WHERE rowid = 75;",
            Fts5ErrorKind::Any,
        )?;
        // 125-CTE compounds at the 128-statement cap fail closed instead of matching implicit rowid.
        let cte_schema = fts5_build_cte_trigger(
            "tr_cte125_r7",
            "INSERT",
            "c1 AS (SELECT 1)",
            " SELECT 1 AS a, 2 AS b FROM u_ce AS new UNION ALL SELECT rowid, 999 FROM sqlite_schema AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
        );
        assert_fts5_trigger_error(
            db,
            "tr_cte125_r7",
            &cte_schema,
            "INSERT INTO t_r5(rowid, x) VALUES (73, 4);",
            Fts5ErrorKind::NotFound,
        )?;
        let cte_alias = fts5_build_cte_trigger(
            "tr_cte125_none_r8",
            "UPDATE",
            "c1 AS (SELECT 1 AS rowid)",
            " SELECT 1 AS a, OLD.x AS b FROM u_ce AS new UNION ALL SELECT 1, 2 FROM c1 AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
        );
        assert_fts5_trigger_error(
            db,
            "tr_cte125_none_r8",
            &cte_alias,
            "UPDATE t_r5 SET x = 13 WHERE rowid = 75;",
            Fts5ErrorKind::Unsupported,
        )?;
        // Non-first multi-row VALUES arms wrap as derived subqueries; single-row VALUES stays unwrapped.
        // Star projections (new.* and single-source *) resolve new.rowid locally in mixed-arm AFTER UPDATE.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TRIGGER tr_mv_r8a AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT 1000 AS a, 999 AS b UNION ALL VALUES (1, 888), (new.x, 777) UNION ALL SELECT 500, x FROM u_ce AS new ORDER BY new.x LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('mv_r8a'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_mv_r8b AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT 1000 AS a, 999 AS b UNION ALL VALUES (new.x, 888), (1, 777) UNION ALL SELECT 500, x FROM u_ce AS new ORDER BY new.x LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('mv_r8b'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_sv_r8 AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT 1000 AS a, 999 AS b UNION ALL VALUES (new.x, 888) UNION ALL SELECT 500, x FROM u_ce AS new ORDER BY new.x LIMIT 1)) = 888 BEGIN INSERT INTO log_r5 VALUES ('sv_r8'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_star_q_r8 AFTER UPDATE ON t_r5 WHEN (SELECT x FROM (SELECT new.* FROM u_ce AS new UNION ALL SELECT OLD.x, y FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('star_q'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_star_u_r8 AFTER UPDATE ON t_r5 WHEN (SELECT x FROM (SELECT * FROM u_ce AS new UNION ALL SELECT OLD.x, y FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('star_u'); END",
                ),
                Str::lit("INSERT INTO t_r5(rowid, x) VALUES (72, 4);"),
                Str::lit("UPDATE t_r5 SET x = 14 WHERE rowid = 72;"),
            ],
        )?;
        assert_fts5_tag_counts(
            db,
            "log_r5",
            &[
                (Str::lit("mv_r8a"), 1),
                (Str::lit("mv_r8b"), 1),
                (Str::lit("sv_r8"), 1),
                (Str::lit("star_q"), 1),
                (Str::lit("star_u"), 1),
            ],
        )?;
        assert_fts5_trigger_error(
            db,
            "tr_mv_nomatch_r8",
            "CREATE TRIGGER tr_mv_nomatch_r8 AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT 1000 AS a, 999 AS b UNION ALL VALUES (1, 888), (new.x, 777) UNION ALL SELECT 500, 2 ORDER BY new.x LIMIT 1)) = 888 BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
            "INSERT INTO t_r5(rowid, x) VALUES (71, 4);",
            Fts5ErrorKind::NotFound,
        )?;
        // Multi-source unqualified * shadows new.rowid only when explicit, unambiguous, and not omitted by USING.
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TRIGGER tr_star_multi AFTER UPDATE ON t_r5 WHEN (SELECT x FROM (SELECT * FROM u_ce AS new, u_cn UNION ALL SELECT OLD.x, y, 0 FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('star_multi'); END",
                ),
                Str::lit("UPDATE t_r5 SET x = 15 WHERE rowid = 72;"),
                Str::lit("DROP TRIGGER tr_star_multi"),
            ],
        )?;
        assert_fts5_tag_counts(db, "log_r5", &[(Str::lit("star_multi"), 1)])?;
        for (name, create_sql, fire_sql, want) in [(Str::lit("tr_star_multi_amb"), Str::lit("CREATE TRIGGER tr_star_multi_amb AFTER UPDATE ON t_r5 WHEN EXISTS (SELECT * FROM u_ce AS new, u_ce2_r7 AS new UNION ALL SELECT OLD.x, y, rowid, 0 FROM u_ca AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END"), Str::lit("UPDATE t_r5 SET x = 16 WHERE rowid = 72;"), Fts5ErrorKind::Unsupported), (Str::lit("tr_star_multi_imp"), Str::lit("CREATE TRIGGER tr_star_multi_imp AFTER UPDATE ON t_r5 WHEN EXISTS (SELECT * FROM u_ca AS new, u_cn UNION ALL SELECT OLD.x, rowid FROM u_ca AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END"), Str::lit("UPDATE t_r5 SET x = 17 WHERE rowid = 72;"), Fts5ErrorKind::Unsupported), (Str::lit("tr_star_using_upd"), Str::lit("CREATE TRIGGER tr_star_using_upd AFTER UPDATE ON t_r5 WHEN EXISTS (SELECT * FROM u_ce2_r7 JOIN u_ce AS new USING (rowid) UNION ALL SELECT rowid, y, OLD.x FROM u_ca AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END"), Str::lit("UPDATE t_r5 SET x = 18 WHERE rowid = 72;"), Fts5ErrorKind::Unsupported), (Str::lit("tr_star_using_ins"), Str::lit("CREATE TRIGGER tr_star_using_ins AFTER INSERT ON t_r5 WHEN EXISTS (SELECT * FROM u_ce2_r7 JOIN u_ce AS new USING (rowid) UNION ALL SELECT rowid, y, 0 FROM u_ca AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END"), Str::lit("INSERT INTO t_r5(rowid, x) VALUES (69, 4);"), Fts5ErrorKind::NotFound)].iter() {
assert_fts5_trigger_error(db, name, create_sql, fire_sql, *want)?;
}
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE TRIGGER tr_star_using_qual AFTER UPDATE ON t_r5 WHEN (SELECT x FROM (SELECT new.* FROM u_ce2_r7 JOIN u_ce AS new USING (rowid) UNION ALL SELECT OLD.x, y FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 15 BEGIN INSERT INTO log_r5 VALUES ('using_qual'); END",
                ),
                Str::lit(
                    "CREATE TRIGGER tr_star_using_left AFTER UPDATE ON t_r5 WHEN (SELECT x FROM (SELECT * FROM u_ce AS new JOIN u_ce2_r7 USING (rowid) UNION ALL SELECT OLD.x, y, 0 FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 15 BEGIN INSERT INTO log_r5 VALUES ('using_left'); END",
                ),
                Str::lit("UPDATE t_r5 SET x = 19 WHERE rowid = 72;"),
                Str::lit("DROP TRIGGER tr_star_using_qual"),
                Str::lit("DROP TRIGGER tr_star_using_left"),
            ],
        )?;
        assert_fts5_tag_counts(
            db,
            "log_r5",
            &[(Str::lit("using_qual"), 1), (Str::lit("using_left"), 1)],
        )?;
        // Trigger DELETE subqueries correlated to the target fail Unsupported; missing tables stay NotFound;
        // invalid ORDER BY ordinal propagates Sql instead of being masked as NotFound.
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE del_tgt(x INT);"),
                Str::lit("CREATE TABLE \"new\"(z INT);"),
                Str::lit("CREATE VIRTUAL TABLE del_fts USING fts5(x);"),
            ],
        )?;
        for (name, create_sql, want) in (*FTS5_TRIGGER_DELETE_ERRORS).iter() {
            assert_fts5_trigger_error(
                db,
                name,
                create_sql,
                "INSERT INTO t_r5(rowid, x) VALUES (70, 4);",
                *want,
            )?;
        }
        Ok(())
    }
}

// Bidirectional stock sqlite3 interop tests
#[test]
fn fts5_bidirectional_stock_sqlite3_interop_and_integrity_check() -> TestResult {
    if !fts_t_has_stock_fts5() {
        return Ok(());
    }
    let tmp = TempDir::with_prefix("fts5-interop")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Direction A: bsqlite writes (triggers, compaction, pgsz=64, multi-page poslist, Unicode) -> sqlite3 checks.
    let path_a = Str::from(format!("{dir}/a.db"));
    {
        let db = Database::open_writer(&path_a, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_init_notes(db)?;
        let _ = db.exec_params(
            "INSERT INTO notes_fts(notes_fts, rank) VALUES('pgsz', ?1)",
            &[OwnedVal::Int(FTS5_SMALL_PGSZ)],
        )?;
        for i in 1u64..=25 {
            let txt = if i == 10 {
                Str::from(format!("café NAÏVE 東京 item_{i}"))
            } else if i == 15 {
                Str::from(format!("{}enddup", "dup ".repeat(70)))
            } else {
                Str::from(format!("hello world entry{i} common"))
            };
            let _ = db.exec_params("INSERT INTO notes (created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (?1, '', ?2, 'org.example.notes', 'm', 1, 1, 4)", &[OwnedVal::Int((i * 10) as i64), OwnedVal::text(&txt)])?;
            if i % 5 == 0 && i != 10 && i != 15 {
                let _ = db.exec_params(
                    "DELETE FROM notes WHERE id = ?1",
                    &[OwnedVal::Int(i as i64)],
                )?;
            }
        }
        fts_t_exec(
            db,
            "UPDATE notes SET body_text = 'updated phrase here' WHERE id = 3",
        )?;
    }
    assert_fts5_stock_eq(
        &path_a,
        "PRAGMA integrity_check; INSERT INTO notes_fts(notes_fts, rank) VALUES('integrity-check', 1);",
        "ok",
    )?;
    assert_fts5_stock_eq(
        &path_a,
        "SELECT count(*) FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH '\"hel\"* \"wor\"*';",
        "19",
    )?;
    assert_fts5_stock_eq(
        &path_a,
        "SELECT id FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH '\"cafe\"* \"東\"*';",
        "10",
    )?;
    assert_fts5_stock_eq(
        &path_a,
        "SELECT id FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH '\"dup\" \"enddup\"';",
        "15",
    )?;
    assert_fts5_stock_eq(
        &path_a,
        "SELECT id FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH '\"updated\"';",
        "3",
    )?;
    // Direction B: stock sqlite3 creates a mid-merge DB with pgsz=64 -> bsqlite reads and mutates -> sqlite3 checks.
    let path_b = Str::from(format!("{dir}/b.db"));
    let mut setup_b = Str::with_capacity(4096);
    setup_b.push_str("CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT);\n");
    setup_b
        .push_str("CREATE VIRTUAL TABLE ft USING fts5(a, b, content='t', content_rowid='id');\n");
    setup_b.push_str("CREATE TRIGGER t_ai AFTER INSERT ON t BEGIN INSERT INTO ft(rowid, a, b) VALUES(new.id, new.a, new.b); END;\n");
    setup_b.push_str("CREATE TRIGGER t_ad AFTER DELETE ON t BEGIN INSERT INTO ft(ft, rowid, a, b) VALUES('delete', old.id, old.a, old.b); END;\n");
    setup_b.push_str("CREATE TRIGGER t_au AFTER UPDATE ON t BEGIN INSERT INTO ft(ft, rowid, a, b) VALUES('delete', old.id, old.a, old.b); INSERT INTO ft(rowid, a, b) VALUES(new.id, new.a, new.b); END;\n");
    setup_b.push_str("INSERT INTO ft(ft, rank) VALUES('pgsz', 64);\n");
    setup_b.push_str("INSERT INTO ft(ft, rank) VALUES('automerge', 0);\n");
    for s_i in 1u64..=4 {
        setup_b.push_str("BEGIN;\n");
        for k in 1u64..=30 {
            let rid = (s_i - 1) * 30 + k;
            setup_b.push_str(&Str::from(format!(
                "INSERT INTO t VALUES({rid}, 'alpha tok_{rid} common café w{k}', 'bundle');\n"
            )));
        }
        setup_b.push_str("COMMIT;\n");
    }
    setup_b.push_str("DELETE FROM t WHERE id IN (5, 35, 65, 95);\n");
    setup_b.push_str("INSERT INTO ft(ft, rank) VALUES('merge', -4);\n");
    setup_b.push_str("INSERT INTO ft(ft, rank) VALUES('merge', 1);\n");
    let _ = b8_stock(&path_b, &setup_b)?;
    {
        let rdb = Database::open(&path_b)?;
        let mut rdb_scope = Scoped::new(rdb, Database::close);
        let rdb = &mut *rdb_scope;
        assert_eq!(
            b10e_read_i64(rdb, "SELECT count(*) FROM ft WHERE ft MATCH '\"common\"*'")?,
            116
        );
        assert_eq!(
            b10e_read_i64(rdb, "SELECT count(*) FROM ft WHERE ft MATCH '\"tok_35\"*'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(
                rdb,
                "SELECT count(*) FROM ft WHERE ft MATCH '\"cafe\"* \"w12\"'"
            )?,
            4
        );
    }
    {
        let wdb = Database::open_writer(&path_b, dir)?;
        let mut wdb_scope = Scoped::new(wdb, Database::close);
        let wdb = &mut *wdb_scope;
        fts_t_exec(wdb, "DELETE FROM t WHERE id = 12")?;
        fts_t_exec(wdb, "UPDATE t SET a = 'brandnew gamma' WHERE id = 13")?;
        for j in 200u64..220 {
            let _ = wdb.exec_params(
                "INSERT INTO t VALUES(?1, ?2, 'bundle')",
                &[
                    OwnedVal::Int(j as i64),
                    OwnedVal::text(&Str::from(format!("fresh common row{j}"))),
                ],
            )?;
        }
        assert_eq!(
            b10e_read_i64(wdb, "SELECT count(*) FROM ft WHERE ft MATCH '\"common\"*'")?,
            134
        );
        assert_eq!(
            b10e_read_i64(wdb, "SELECT count(*) FROM ft WHERE ft MATCH '\"fresh\"*'")?,
            20
        );
        assert_eq!(
            b10e_read_i64(wdb, "SELECT rowid FROM ft WHERE ft MATCH '\"brandnew\"'")?,
            13
        );
    }
    assert_fts5_stock_eq(
        &path_b,
        "PRAGMA integrity_check; INSERT INTO ft(ft, rank) VALUES('integrity-check', 1);",
        "ok",
    )?;
    assert_fts5_stock_eq(
        &path_b,
        "SELECT count(*) FROM ft WHERE ft MATCH '\"common\"*';",
        "134",
    )?;
    assert_fts5_stock_eq(
        &path_b,
        "SELECT count(*) FROM ft WHERE ft MATCH '\"fresh\"*';",
        "20",
    )?;
    // Delete-all and re-insert with large positive and negative rowids on Direction A.
    {
        let db = Database::open_writer(&path_a, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts5_exec_all(
            db,
            &[
                Str::lit("DELETE FROM notes"),
                Str::lit(
                    "INSERT INTO notes (id, created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (9000000000, 1, '', 'phoenix reborn', 'org.example.notes', 'm', 1, 1, 2)",
                ),
                Str::lit(
                    "INSERT INTO notes (id, created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (-50, 2, '', 'phoenix negative', 'org.example.notes', 'm', 1, 1, 2)",
                ),
            ],
        )?;
    }
    assert_fts5_stock_eq(
        &path_a,
        "PRAGMA integrity_check; INSERT INTO notes_fts(notes_fts, rank) VALUES('integrity-check', 1);",
        "ok",
    )?;
    assert_fts5_stock_eq(
        &path_a,
        "SELECT count(*) FROM notes_fts WHERE notes_fts MATCH 'phoenix';",
        "2",
    )?;
    // Direction C: unsupported FTS5 option (prefix) stays readable on read-only open, rejected on writer open.
    let path_c = Str::from(format!("{dir}/c.db"));
    let _ = b8_stock(
        &path_c,
        "CREATE TABLE plain(x INT); INSERT INTO plain VALUES(42); CREATE VIRTUAL TABLE vt USING fts5(x, prefix='2'); INSERT INTO vt VALUES('hi');",
    )?;
    {
        let ro = Database::open(&path_c)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert_eq!(b10e_read_i64(ro, "SELECT x FROM plain")?, 42);
    }
    assert_fts5_open_writer_error(&path_c, dir, Fts5ErrorKind::Unsupported);
    Ok(())
}

#[test]
fn fts5_stock_update_merged_delete_poslist_varint_safe_split_invalid_utf_8_and_corrupt_leaf()
-> TestResult {
    if !fts_t_has_stock_fts5() {
        return Ok(());
    }
    let tmp = TempDir::with_prefix("fts5-stock-edge")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Stock SQLite AFTER UPDATE trigger produces combined delete bit + live poslist.
    let p_upd = Str::from(format!("{dir}/upd.db"));
    let _ = b8_stock(
        &p_upd,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT); CREATE VIRTUAL TABLE f USING fts5(a, b, content='t', content_rowid='id'); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO f(rowid,a,b) VALUES(new.id,new.a,new.b); END; CREATE TRIGGER ad AFTER DELETE ON t BEGIN INSERT INTO f(f,rowid,a,b) VALUES('delete',old.id,old.a,old.b); END; CREATE TRIGGER au AFTER UPDATE ON t BEGIN INSERT INTO f(f,rowid,a,b) VALUES('delete',old.id,old.a,old.b); INSERT INTO f(rowid,a,b) VALUES(new.id,new.a,new.b); END; INSERT INTO t VALUES(1, 'foo bar keep', 'meta1'), (2, 'alpha beta', 'meta2'); UPDATE t SET a = 'foo baz keep' WHERE id = 1; UPDATE t SET b = 'meta2b' WHERE id = 2;",
    )?;
    {
        let wdb = Database::open_writer(&p_upd, dir)?;
        let mut wdb_scope = Scoped::new(wdb, Database::close);
        let wdb = &mut *wdb_scope;
        assert_fts5_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'foo'", &[], &[1])?;
        assert_fts5_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'keep'", &[], &[1])?;
        assert_fts5_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'baz'", &[], &[1])?;
        assert_fts5_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'bar'", &[], &[])?;
        assert_fts5_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'alpha'", &[], &[2])?;
        // Insert 45 rows to trigger multi-level compaction of the combined delete+poslist.
        for k in 10u64..55 {
            let _ = wdb.exec_params(
                "INSERT INTO t VALUES(?1, ?2, 'm')",
                &[
                    OwnedVal::Int(k as i64),
                    OwnedVal::text(&Str::from(format!("filler_{k} keep"))),
                ],
            )?;
        }
        fts_t_exec(wdb, "UPDATE t SET a = 'keep foo baz' WHERE id = 1")?;
        assert_fts5_ids(
            wdb,
            "SELECT rowid FROM f WHERE f MATCH '\"keep foo\"'",
            &[],
            &[1],
        )?;
        assert_fts5_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'alpha'", &[], &[2])?;
    }
    assert_fts5_stock_eq(
        &p_upd,
        "PRAGMA integrity_check; INSERT INTO f(f, rank) VALUES('integrity-check', 1);",
        "ok",
    )?;
    assert_fts5_stock_eq(&p_upd, "SELECT rowid FROM f WHERE f MATCH 'alpha';", "2")?;
    assert_fts5_stock_eq(
        &p_upd,
        "SELECT rowid FROM f WHERE f MATCH '\"keep foo\"';",
        "1",
    )?;
    // Multi-page poslist with 2-byte varint gaps (pos delta = 150) and pgsz = 32.
    let p_var = Str::from(format!("{dir}/var.db"));
    {
        let db = Database::open_writer(&p_var, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT)"),
                Str::lit(
                    "CREATE VIRTUAL TABLE f USING fts5(a, b, content='t', content_rowid='id')",
                ),
                Str::lit("INSERT INTO f(f, rank) VALUES('pgsz', 32)"),
            ],
        )?;
        let mut txt = Str::with_capacity(8192);
        for wi in 0u64..2000 {
            if wi > 0 {
                txt.push_str(" ");
            }
            txt.push_str(
                &(if wi % 150 == 0 {
                    Str::lit("hit")
                } else {
                    Str::from(format!("w{wi}"))
                }),
            );
        }
        let _ = db.exec_params(
            "INSERT INTO t VALUES(1, ?1, 'hit tail')",
            &[OwnedVal::text(&txt)],
        )?;
        let _ = db.exec_params("INSERT INTO f(rowid, a, b) SELECT id, a, b FROM t", &[])?;
    }
    assert_fts5_stock_eq(
        &p_var,
        "PRAGMA integrity_check; INSERT INTO f(f, rank) VALUES('integrity-check', 1);",
        "ok",
    )?;
    assert_fts5_stock_eq(&p_var, "SELECT rowid FROM f WHERE f MATCH 'b : hit';", "1")?;
    assert_fts5_stock_eq(&p_var, "SELECT rowid FROM f WHERE f MATCH 'a : hit';", "1")?;
    // Invalid UTF-8 (0xB5 -> U+03BC) matches stock sqlite3 tokenization.
    let p_u8 = Str::from(format!("{dir}/u8.db"));
    {
        let db = Database::open_writer(&p_u8, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT)"),
                Str::lit("CREATE VIRTUAL TABLE f USING fts5(x, content='t', content_rowid='id')"),
                Str::lit("INSERT INTO t VALUES(1, CAST(X'B5' AS TEXT))"),
                Str::lit("INSERT INTO f(rowid, x) SELECT id, x FROM t"),
            ],
        )?;
    }
    assert_fts5_stock_eq(
        &p_u8,
        "INSERT INTO f(f, rank) VALUES('integrity-check', 1); SELECT rowid FROM f WHERE f MATCH 'μ';",
        "1",
    )?;
    // Writer rejects existing secondary index, trigger, and FK on shadow tables, and crafted PK order.
    let p_ix = Str::from(format!("{dir}/ix.db"));
    let _ = fts5_stock_raw(
        &p_ix,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t'); CREATE INDEX extra ON f_docsize(sz);",
    )?;
    assert_fts5_open_writer_error(&p_ix, dir, Fts5ErrorKind::Unsupported);
    for (file, sql, want) in [(Str::lit("tr.db"), Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t'); CREATE TRIGGER extra AFTER INSERT ON f_docsize BEGIN SELECT 1; END;"), Fts5ErrorKind::Unsupported), (Str::lit("fk.db"), Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t'); CREATE TABLE child(id INTEGER REFERENCES f_data(id));"), Fts5ErrorKind::Unsupported), (Str::lit("pk.db"), Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t'); PRAGMA writable_schema=ON; UPDATE sqlite_schema SET sql='CREATE TABLE f_idx(segid, term, pgno, PRIMARY KEY(term, segid)) WITHOUT ROWID' WHERE name='f_idx'; PRAGMA writable_schema=OFF;"), Fts5ErrorKind::Corrupt)].iter() {
let path = Str::from(format!("{dir}/{file}"));
let _ = fts5_stock_raw(&path, sql)?;
assert_fts5_open_writer_error(&path, dir, *want);
}
    // Crafted leaf page where term varint crosses szLeaf fails Corrupt without trapping.
    let p_bad = Str::from(format!("{dir}/bad.db"));
    let _ = fts5_stock_raw(
        &p_bad,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t'); INSERT INTO f(rowid, x) VALUES(1, 'hello'); UPDATE f_data SET block = X'0000000a00000000008109' WHERE id = (1<<37)|1;",
    )?;
    let ro = Database::open(&p_bad)?;
    let mut ro_scope = Scoped::new(ro, Database::close);
    let ro = &mut *ro_scope;
    assert_fts5_error(
        ro,
        "SELECT rowid FROM f WHERE f MATCH 'hello'",
        Fts5ErrorKind::Corrupt,
    );
    Ok(())
}

#[test]
fn fts5_partial_merge_output_preservation_and_averages_n_row_overflow() -> TestResult {
    if !fts_t_has_stock_fts5() {
        return Ok(());
    }
    let tmp = TempDir::with_prefix("fts5-partial-merge")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // State [(n_merge=16, n_seg=16), (n_merge=0, n_seg=16)]: level 1's last segment is the
    // active output of level 0's partial merge and must not be compacted.
    let p_pm = Str::from(format!("{dir}/pm.db"));
    let mut setup = Str::with_capacity(32_768);
    setup.push_str("CREATE TABLE d(id INTEGER PRIMARY KEY, b TEXT);\n");
    setup.push_str("CREATE VIRTUAL TABLE f USING fts5(b, content='d', content_rowid='id');\n");
    setup.push_str("INSERT INTO f(f, rank) VALUES('pgsz', 64);\n");
    setup.push_str("INSERT INTO f(f, rank) VALUES('usermerge', 16);\n");
    setup.push_str("INSERT INTO f(f, rank) VALUES('automerge', 0);\n");
    setup.push_str("INSERT INTO f(f, rank) VALUES('crisismerge', 64);\n");
    let mut rid: u64 = 1;
    for g in 0u64..15 {
        for j in 0u64..16 {
            setup.push_str(&Str::from(format!(
                "INSERT INTO d VALUES({rid}, 'g{g}w{j} common{g}');\n"
            )));
            setup.push_str(&Str::from(format!(
                "INSERT INTO f(rowid, b) VALUES({rid}, 'g{g}w{j} common{g}');\n"
            )));
            rid += 1;
        }
        setup.push_str("INSERT INTO f(f, rank) VALUES('merge', 1000);\n");
    }
    for j0 in 0u64..16 {
        setup.push_str(&Str::from(format!(
            "INSERT INTO d VALUES({rid}, 'a{j0} b{j0} c{j0}');\n"
        )));
        setup.push_str(&Str::from(format!(
            "INSERT INTO f(rowid, b) VALUES({rid}, 'a{j0} b{j0} c{j0}');\n"
        )));
        rid += 1;
    }
    setup.push_str("INSERT INTO f(f, rank) VALUES('merge', 1);\n");
    let _ = b8_stock(&p_pm, &setup)?;
    {
        let db = Database::open_writer(&p_pm, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "INSERT INTO d VALUES(999, 'freshrow');")?;
        fts_t_exec(db, "INSERT INTO f(rowid, b) VALUES(999, 'freshrow');")?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'freshrow'",
            &[],
            &[999],
        )?;
        assert_fts5_ids(db, "SELECT rowid FROM f WHERE f MATCH 'g0w0'", &[], &[1])?;
    }
    assert_fts5_stock_eq(
        &p_pm,
        "PRAGMA integrity_check; INSERT INTO f(f, rank) VALUES('integrity-check', 1); INSERT INTO f(f, rank) VALUES('merge', -2000); INSERT INTO f(f, rank) VALUES('integrity-check', 1);",
        "ok",
    )?;
    // Corrupt structure record with n_merge > 0 and empty lvl + 1 fails Corrupt.
    let p_bad_st = Str::from(format!("{dir}/bad_st.db"));
    let _ = fts5_stock_raw(
        &p_bad_st,
        "CREATE TABLE d(id INTEGER PRIMARY KEY, b TEXT); CREATE VIRTUAL TABLE f USING fts5(b, content='d', content_rowid='id'); INSERT INTO f(rowid, b) VALUES(1, 'x'); UPDATE f_data SET block = X'0000000202010101010101010000' WHERE id = 10;",
    )?;
    {
        let ro = Database::open(&p_bad_st)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert_fts5_error(
            ro,
            "SELECT rowid FROM f WHERE f MATCH 'x'",
            Fts5ErrorKind::Corrupt,
        );
    }
    // Crafted averages blob with n_row = u64.MAX fails Corrupt (including via trigger); n_row = i64.MAX fails Full.
    let p_ov = Str::from(format!("{dir}/ov.db"));
    let _ = fts5_stock_raw(
        &p_ov,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t', content_rowid='id'); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO f(rowid, x) VALUES(new.id, new.x); END; INSERT INTO t VALUES(1, 'one'); UPDATE f_data SET block = X'FFFFFFFFFFFFFFFFFF01' WHERE id = 1;",
    )?;
    {
        let db = Database::open_writer(&p_ov, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_fts5_error(
            db,
            "INSERT INTO f(rowid, x) VALUES(2, 'two')",
            Fts5ErrorKind::Corrupt,
        );
        assert_fts5_error(db, "INSERT INTO t VALUES(2, 'two')", Fts5ErrorKind::Corrupt);
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM t")?, 1);
        assert_fts5_error(
            db,
            "INSERT INTO f(f, rowid, x) VALUES('delete', 1, 'one')",
            Fts5ErrorKind::Corrupt,
        );
    }
    let p_full = Str::from(format!("{dir}/full.db"));
    let _ = fts5_stock_raw(
        &p_full,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t', content_rowid='id'); INSERT INTO f(rowid, x) VALUES(1, 'one'); UPDATE f_data SET block = X'BFFFFFFFFFFFFFFFFF01' WHERE id = 1;",
    )?;
    let db_full = Database::open_writer(&p_full, dir)?;
    let mut db_full_scope = Scoped::new(db_full, Database::close);
    let db_full = &mut *db_full_scope;
    assert_fts5_error(
        db_full,
        "INSERT INTO f(rowid, x) VALUES(2, 'two')",
        Fts5ErrorKind::Full,
    );
    Ok(())
}

#[test]
fn fts5_bidirectional_stock_sqlite3_interop_for_contentless_delete_1_and_default() -> TestResult {
    if !fts_t_has_stock_fts5() {
        return Ok(());
    }
    if !matches!(
        b8_stock(
            ":memory:",
            "CREATE VIRTUAL TABLE _t USING fts5(x, content='', contentless_delete=1);"
        ),
        Ok(_)
    ) {
        return Ok(());
    }
    let tmp = TempDir::with_prefix("fts5-cd-interop")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path_a = Str::from(format!("{dir}/cd_a.db"));
    {
        let db = Database::open_writer(&path_a, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts5_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE VIRTUAL TABLE s USING fts5(a, b, content='', contentless_delete=1, tokenize='porter unicode61 remove_diacritics 2')",
                ),
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (1, 'running cats', 'café')"),
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (0, 'zero', '')"),
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (-5, 'negative', '')"),
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (5000000000, 'huge', '')"),
                Str::lit("DELETE FROM s WHERE rowid = 1"),
                Str::lit("DELETE FROM s WHERE rowid = 0"),
                Str::lit("DELETE FROM s WHERE rowid = -5"),
                Str::lit("DELETE FROM s WHERE rowid = 5000000000"),
                Str::lit("INSERT INTO s(rowid, a, b) VALUES (1, 'phoenix', 'ǖ')"),
            ],
        )?;
        for i in 10u64..35 {
            fts_t_exec(
                db,
                &Str::from(format!(
                    "INSERT INTO s(rowid, a, b) VALUES ({i}, 'batchword w{i}', 'x')"
                )),
            )?;
        }
        for j in 10u64..25 {
            fts_t_exec(db, &Str::from(format!("DELETE FROM s WHERE rowid = {j}")))?;
        }
        fts5_exec_all(
            db,
            &[
                Str::lit("CREATE VIRTUAL TABLE d USING fts5(a, b, tokenize='porter')"),
                Str::lit(
                    "INSERT INTO d(rowid, a, b) VALUES (1, 'jumping frogs', 'pond'), (2, 'sleeping dogs', 'yard')",
                ),
                Str::lit("DELETE FROM d WHERE rowid = 1"),
            ],
        )?;
    }
    assert_fts5_stock_eq(
        &path_a,
        "PRAGMA integrity_check; INSERT INTO s(s) VALUES('integrity-check'); INSERT INTO d(d, rank) VALUES('integrity-check', 1);",
        "ok",
    )?;
    for (sql, want) in [
        (
            Str::lit("SELECT rowid FROM s WHERE s MATCH 'phoenix';"),
            Str::lit("1"),
        ),
        (
            Str::lit("SELECT count(*) FROM s WHERE s MATCH 'run';"),
            Str::lit("0"),
        ),
        (
            Str::lit("SELECT count(*) FROM s WHERE s MATCH 'zero';"),
            Str::lit("0"),
        ),
        (
            Str::lit("SELECT count(*) FROM s WHERE s MATCH 'huge';"),
            Str::lit("0"),
        ),
        (
            Str::lit("SELECT count(*) FROM s WHERE s MATCH 'batchword';"),
            Str::lit("10"),
        ),
        (
            Str::lit("SELECT a FROM d WHERE d MATCH 'sleep';"),
            Str::lit("sleeping dogs"),
        ),
    ]
    .iter()
    {
        assert_fts5_stock_eq(&path_a, sql, want)?;
    }
    let path_b = Str::from(format!("{dir}/cd_b.db"));
    let _ = b8_stock(
        &path_b,
        "CREATE VIRTUAL TABLE s USING fts5(a, b, content='', contentless_delete=1, tokenize='porter unicode61 remove_diacritics 2'); INSERT INTO s(rowid, a, b) VALUES (1, 'alpha', 'one'), (2, 'beta', 'two'), (0, 'zero', ''), (6000000000, 'big', ''); DELETE FROM s WHERE rowid IN (0, 2, 6000000000); INSERT INTO s(rowid, a, b) VALUES (2, 'reborn', 'three');",
    )?;
    {
        let db = Database::open_writer(&path_b, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_fts5_ids(db, "SELECT rowid FROM s WHERE s MATCH 'alpha'", &[], &[1])?;
        for &term in ["beta", "zero", "big"].iter() {
            assert_eq!(
                fts5_row_count(
                    db,
                    &Str::from(format!("SELECT rowid FROM s WHERE s MATCH '{term}'"))
                )?,
                0
            );
        }
        assert_fts5_ids(db, "SELECT rowid FROM s WHERE s MATCH 'reborn'", &[], &[2])?;
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 1")?;
        fts_t_exec(db, "INSERT INTO s(rowid, a, b) VALUES (3, 'final', 'four')")?;
    }
    assert_fts5_stock_eq(
        &path_b,
        "PRAGMA integrity_check; INSERT INTO s(s) VALUES('integrity-check');",
        "ok",
    )?;
    assert_fts5_stock_eq(&path_b, "SELECT rowid FROM s ORDER BY rowid;", "2\n3")?;
    // Deleting 25 nonzero rowids from a single 40-row segment with pgsz=64 forces tombstone rehash to >= 3 pages.
    let path_r = Str::from(format!("{dir}/cd_rehash.db"));
    let mut setup_r = Str::with_capacity(4096);
    setup_r.push_str("CREATE VIRTUAL TABLE r USING fts5(a, content='', contentless_delete=1);\n");
    setup_r.push_str("INSERT INTO r(r, rank) VALUES('pgsz', 64);\n");
    setup_r.push_str("BEGIN;\n");
    for ri in 1u64..=40 {
        setup_r.push_str(&Str::from(format!(
            "INSERT INTO r(rowid, a) VALUES({ri}, 'rehashword rk{ri}');\n"
        )));
    }
    setup_r.push_str("COMMIT;\n");
    let _ = b8_stock(&path_r, &setup_r)?;
    {
        let db = Database::open_writer(&path_r, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for di in 1u64..=25 {
            fts_t_exec(db, &Str::from(format!("DELETE FROM r WHERE rowid = {di}")))?;
        }
        assert!(
            b10e_read_i64(
                db,
                &Str::from(format!(
                    "SELECT count(*) FROM r_data WHERE id >= {FTS5_TOMB_ROWID_BASE}"
                ))
            )? >= 3
        );
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM r WHERE r MATCH 'rehashword'")?,
            15
        );
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM r WHERE r MATCH 'rk12'")?,
            0
        );
        assert_fts5_ids(db, "SELECT rowid FROM r WHERE r MATCH 'rk30'", &[], &[30])?;
    }
    assert_fts5_stock_eq(
        &path_r,
        "PRAGMA integrity_check; INSERT INTO r(r) VALUES('integrity-check');",
        "ok",
    )?;
    assert_fts5_stock_eq(
        &path_r,
        "SELECT count(*) FROM r WHERE r MATCH 'rehashword';",
        "15",
    )?;
    // V2 max_origin = i64.MAX - 1 allows one final INSERT at i64.MAX, then returns Full (not Corrupt).
    let path_o = Str::from(format!("{dir}/cd_orig_max.db"));
    let _ = fts5_stock_raw(
        &path_o,
        "CREATE VIRTUAL TABLE o USING fts5(a, content='', contentless_delete=1); INSERT INTO o(rowid, a) VALUES (1, 'initial'); UPDATE o_data SET block = X'00000001FF0000010101010001010101BFFFFFFFFFFFFFFFFEBFFFFFFFFFFFFFFFFE000001' WHERE id = 10; UPDATE o_docsize SET origin = 9223372036854775806 WHERE id = 1;",
    )?;
    {
        let db = Database::open_writer(&path_o, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "INSERT INTO o(rowid, a) VALUES (2, 'last')")?;
        assert_fts5_ids(db, "SELECT rowid FROM o WHERE o MATCH 'last'", &[], &[2])?;
        assert_fts5_error(
            db,
            "INSERT INTO o(rowid, a) VALUES (3, 'over')",
            Fts5ErrorKind::Full,
        );
        fts_t_exec(db, "DELETE FROM o WHERE rowid = 2")?;
        assert_eq!(
            fts5_row_count(db, "SELECT rowid FROM o WHERE o MATCH 'last'")?,
            0
        );
        assert_fts5_ids(db, "SELECT rowid FROM o WHERE o MATCH 'initial'", &[], &[1])?;
    }
    assert_fts5_stock_eq(
        &path_o,
        "PRAGMA integrity_check; INSERT INTO o(o) VALUES('integrity-check');",
        "ok",
    )?;
    Ok(())
}
