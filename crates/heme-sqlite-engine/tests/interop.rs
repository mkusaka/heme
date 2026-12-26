//! The engine and other SQLite implementations on the same database files.
//!
//! The tests that need `sqlite3`, or its FTS5, say so and do nothing where it is missing. The
//! comparison with Blood is ignored by default: set `HEME_BLOOD_BIN` to the directory of `bsqlite` and run it with
//! `cargo nextest run -p heme-sqlite-engine --test interop --run-ignored only`.
use heme_sqlite_engine::{Database, error_text, execute_script};
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

/// A private directory that is removed with the test.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("heme-interop-{}-{n}", std::process::id()));
        std::fs::create_dir(&p).unwrap();
        Dir(p)
    }
    fn at(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().into()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs a script with the engine and returns its tab separated answer.
#[track_caller]
fn engine(db: &str, sql: &str) -> String {
    let mut out = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(format!("{db}.out"))
        .unwrap();
    if let Err(e) = execute_script(db, sql, false, out.as_raw_fd()) {
        panic!("engine: {}: {sql}", error_text(e));
    }
    let mut text = String::new();
    out.rewind().unwrap();
    out.read_to_string(&mut text).unwrap();
    text
}

fn have_sqlite3() -> bool {
    let run = Command::new("sqlite3").arg("-version").output();
    let found = run.is_ok_and(|o| o.status.success());
    if !found {
        eprintln!("skipped: sqlite3 is not installed");
    }
    found
}

#[track_caller]
fn piped(program: &str, args: &[&str], stdin: &str) -> String {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let o = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success() && err.is_empty(), "{program}: {err}");
    String::from_utf8(o.stdout).unwrap()
}

/// Runs a script with `sqlite3`. Vendor builds change defaults: some keep `-wal` and `-shm` when the
/// last connection closes, or create databases with auto-vacuum or an old schema format, which the
/// engine does not write. The first commands restore the usual behavior and hide what they print.
#[track_caller]
fn sqlite3(db: &str, sql: &str) -> String {
    let mut args = vec!["-batch", "-list"];
    for setup in [
        ".output /dev/null",
        ".filectrl persist_wal 0",
        ".dbconfig legacy_file_format off",
        "PRAGMA auto_vacuum=0;",
        ".output stdout",
    ] {
        args.extend(["-cmd", setup]);
    }
    args.push(db);
    piped("sqlite3", &args, sql)
}

const SCHEMA: &str = "
CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b, c REAL DEFAULT 1.5, d AS (length(a)) STORED);
CREATE INDEX t_a ON t(a COLLATE NOCASE, id DESC);
CREATE UNIQUE INDEX t_b ON t(b) WHERE b IS NOT NULL;
CREATE TABLE w(k TEXT PRIMARY KEY, v BLOB) WITHOUT ROWID;
CREATE TABLE s(n INTEGER PRIMARY KEY AUTOINCREMENT, note TEXT);
CREATE TRIGGER t_del AFTER DELETE ON t BEGIN INSERT INTO s(note) VALUES('deleted ' || OLD.id); END;
CREATE VIEW big AS SELECT id, length(b) AS n FROM t WHERE length(b) > 1000;
";

/// The numbers from `from` as a table with one column `i`. The engine has no recursive queries.
fn numbers(from: i64, count: i64) -> String {
    let list: Vec<String> = (from..from + count).map(|i| i.to_string()).collect();
    format!("(SELECT value AS i FROM json_each('[{}]'))", list.join(","))
}

/// Inserts, updates and deletes that move cells, split pages and use overflow chains.
fn change(round: i64) -> String {
    let base = round * 1000;
    format!(
        "BEGIN;
INSERT INTO t(id,a,b) SELECT i, printf('Key%03d',(i*37)%150), printf('%0*d', 5+(i*211)%2600, i) FROM {};
INSERT OR REPLACE INTO w SELECT 'k'||(id%90), zeroblob(id%700) FROM t WHERE id>{base};
UPDATE t SET a=a||'-{round}', c=id/7.0 WHERE id%5=0;
DELETE FROM t WHERE id%7={};
COMMIT;
",
        numbers(base + 1, 150),
        round % 7
    )
}

/// Every value with its type. How a real is written depends on the version of SQLite, also in
/// `quote`, so `c` is split into its integer part and 55 bits of fraction, which loses nothing.
const CONTENTS: &str = "
SELECT quote(id)||'|'||quote(a)||'|'||quote(b)||'|'||typeof(c)||'|'||CAST(c AS INTEGER)||'|'||CAST((c-CAST(c AS INTEGER))*(1<<55) AS INTEGER)||'|'||quote(d) FROM t ORDER BY id;
SELECT id FROM t WHERE a LIKE 'key0%' ORDER BY a COLLATE NOCASE, id DESC;
SELECT quote(k)||'|'||quote(v) FROM w ORDER BY k;
SELECT n||'|'||note FROM s ORDER BY n;
SELECT count(*)||'|'||coalesce(sum(n),0) FROM big;
SELECT type||'|'||name||'|'||coalesce(sql,'') FROM sqlite_schema ORDER BY name;
";

const SETTINGS: [(&str, u32); 6] = [
    ("DELETE", 512),
    ("DELETE", 4096),
    ("DELETE", 65536),
    ("WAL", 512),
    ("WAL", 4096),
    ("WAL", 65536),
];

fn header((journal, page): (&str, u32)) -> String {
    format!("PRAGMA page_size={page}; PRAGMA journal_mode={journal};")
}

/// Fails with the first line that differs.
#[track_caller]
fn same(what: &str, sqlite3: &str, engine: &str) {
    if sqlite3 == engine {
        return;
    }
    let (mut a, mut b) = (sqlite3.lines(), engine.lines());
    let mut n = 1;
    loop {
        let (x, y) = (a.next(), b.next());
        assert!(
            x == y && x.is_some(),
            "{what}: line {n} differs\nsqlite3: {x:?}\nengine:  {y:?}"
        );
        n += 1;
    }
}

/// Both engines read the same contents and find nothing wrong.
#[track_caller]
fn agree(db: &str) {
    let ours = engine(db, CONTENTS);
    assert!(ours.lines().count() > 100);
    same(db, &sqlite3(db, CONTENTS), &ours);
    let check = "PRAGMA integrity_check; PRAGMA foreign_key_check;";
    assert_eq!(sqlite3(db, check), "ok\n");
    assert_eq!(engine(db, check), "ok\n");
}

#[test]
fn sqlite3_reads_what_the_engine_writes() {
    if !have_sqlite3() {
        return;
    }
    let d = Dir::new();
    for (i, s) in SETTINGS.into_iter().enumerate() {
        let db = d.at(&format!("{i}.db"));
        engine(&db, &(header(s) + SCHEMA));
        for round in 0..3 {
            engine(&db, &change(round));
            agree(&db);
        }
    }
}

#[test]
fn the_engine_reads_what_sqlite3_writes() {
    if !have_sqlite3() {
        return;
    }
    let d = Dir::new();
    for (i, s) in SETTINGS.into_iter().enumerate() {
        let db = d.at(&format!("{i}.db"));
        sqlite3(&db, &(header(s) + SCHEMA));
        for round in 0..3 {
            sqlite3(&db, &change(round));
            agree(&db);
        }
    }
}

#[test]
fn the_engine_and_sqlite3_take_turns_writing_one_file() {
    if !have_sqlite3() {
        return;
    }
    let d = Dir::new();
    for (i, s) in SETTINGS.into_iter().enumerate() {
        let db = d.at(&format!("{i}.db"));
        engine(&db, &(header(s) + SCHEMA));
        for round in 0..4 {
            if round % 2 == 0 {
                sqlite3(&db, &change(round));
            } else {
                engine(&db, &change(round));
            }
            agree(&db);
        }
        engine(
            &db,
            "DELETE FROM t WHERE id%3; VACUUM; ALTER TABLE t ADD COLUMN e DEFAULT 'new';",
        );
        agree(&db);
        sqlite3(&db, "DROP INDEX t_a; REINDEX; VACUUM;");
        agree(&db);
    }
}

#[test]
fn an_fts5_index_works_for_both() {
    if !have_sqlite3() {
        return;
    }
    let modules = "SELECT count(*) FROM pragma_module_list WHERE name='fts5';";
    if sqlite3(":memory:", modules) != "1\n" {
        eprintln!("skipped: this sqlite3 has no FTS5");
        return;
    }
    let d = Dir::new();
    let db = d.at("f.db");
    let add = |from: i64| {
        let n = numbers(from, 80);
        format!(
            "INSERT INTO f(rowid, body) SELECT i, 'word'||(i%9)||' common text'||(i%4) FROM {n};"
        )
    };
    let find = "SELECT rowid FROM f WHERE f MATCH 'word3' ORDER BY rowid; SELECT count(*) FROM f WHERE f MATCH 'common text1';";
    engine(
        &db,
        &format!("CREATE VIRTUAL TABLE f USING fts5(body); {}", add(1)),
    );
    sqlite3(&db, &add(100));
    engine(&db, &format!("{} DELETE FROM f WHERE rowid%5=0;", add(200)));
    assert_eq!(engine(&db, find), sqlite3(&db, find));
    let check = "INSERT INTO f(f) VALUES('integrity-check'); PRAGMA integrity_check;";
    assert_eq!(sqlite3(&db, check), "ok\n");
}

/// `sqlite3` copies its own files while a connection is open, which is what a crash leaves behind.
#[track_caller]
fn left_by_sqlite3(d: &Dir, name: &str, sql: &str) -> String {
    let (live, dead) = (
        d.at(&format!("{name}-live.db")),
        d.at(&format!("{name}.db")),
    );
    let copy: String = ["", "-wal", "-journal"]
        .iter()
        .map(|x| format!(".shell cp '{live}{x}' '{dead}{x}' 2>/dev/null || true\n"))
        .collect();
    sqlite3(&live, &format!("{sql}\n{copy}"));
    dead
}

#[test]
fn the_engine_recovers_a_log_that_sqlite3_left_behind() {
    if !have_sqlite3() {
        return;
    }
    let d = Dir::new();
    let sql =
        header(("WAL", 1024)) + "PRAGMA wal_autocheckpoint=0;" + SCHEMA + &change(0) + &change(1);
    // The last transaction has no commit record and must disappear.
    let open = "PRAGMA cache_size=2; BEGIN; UPDATE t SET b='lost'||id; DELETE FROM w;";
    let db = left_by_sqlite3(&d, "wal", &(sql + open));
    assert!(std::fs::metadata(db.clone() + "-wal").unwrap().len() > 100_000);
    assert_eq!(
        engine(&db, "SELECT count(*) FROM t WHERE b LIKE 'lost%'"),
        "0\n"
    );
    engine(&db, &change(2));
    agree(&db);
}

#[test]
fn the_engine_rolls_back_a_journal_that_sqlite3_left_behind() {
    if !have_sqlite3() {
        return;
    }
    let d = Dir::new();
    let sql = header(("DELETE", 1024)) + SCHEMA + &change(0) + &change(1);
    let open = "PRAGMA cache_size=2; BEGIN; UPDATE t SET b='lost'||id; DELETE FROM w;";
    let db = left_by_sqlite3(&d, "journal", &(sql + open));
    assert!(std::fs::metadata(db.clone() + "-journal").unwrap().len() > 10_000);
    assert_eq!(
        engine(&db, "SELECT count(*) FROM t WHERE b LIKE 'lost%'"),
        "0\n"
    );
    engine(&db, &change(2));
    agree(&db);
}

#[test]
fn sqlite3_recovers_a_log_that_the_engine_left_behind() {
    if !have_sqlite3() {
        return;
    }
    let d = Dir::new();
    let (live, dead) = (d.at("live.db"), d.at("dead.db"));
    engine(&live, &(header(("WAL", 4096)) + SCHEMA));
    let mut db = Database::open_writer(&live, "").ok().unwrap();
    db.exec(&change(0)).ok().unwrap();
    // Never committed.
    db.exec("BEGIN; UPDATE t SET b='lost'||id;").ok().unwrap();
    for x in ["", "-wal"] {
        std::fs::copy(format!("{live}{x}"), format!("{dead}{x}")).unwrap();
    }
    db.close();
    assert_eq!(
        sqlite3(&dead, "SELECT count(*) FROM t WHERE b LIKE 'lost%';"),
        "0\n"
    );
    agree(&dead);
}

/// Salts, and the checksums that depend on them, are random in every log.
fn without_salts(mut log: Vec<u8>) -> Vec<u8> {
    if log.len() < 32 {
        return log;
    }
    let page = u32::from_be_bytes(log[8..12].try_into().unwrap()) as usize;
    log[16..32].fill(0);
    let mut at = 32;
    while at + 24 + page <= log.len() {
        log[at + 8..at + 24].fill(0);
        at += 24 + page;
    }
    log
}

#[test]
#[ignore = "needs Blood's bsqlite in HEME_BLOOD_BIN"]
fn files_are_byte_identical_to_bloods() {
    let bin = std::env::var("HEME_BLOOD_BIN").expect("HEME_BLOOD_BIN is set");
    let blood = |db: &str, sql: &str| piped(&format!("{bin}/bsqlite"), &[db], sql);
    let d = Dir::new();
    for (i, s) in SETTINGS.into_iter().enumerate() {
        let (a, b) = (
            d.at(&format!("{i}-blood.db")),
            d.at(&format!("{i}-heme.db")),
        );
        let mut steps = vec![header(s) + SCHEMA];
        steps.extend((0..5).map(change));
        steps.push("DELETE FROM t WHERE id%3; VACUUM; ALTER TABLE t ADD COLUMN e;".into());
        steps.push(CONTENTS.into());
        for sql in steps {
            assert_eq!(blood(&a, &sql), engine(&b, &sql));
            for x in ["", "-wal", "-journal"] {
                let read = |p: &str| std::fs::read(format!("{p}{x}")).ok();
                let (mut x1, mut x2) = (read(&a), read(&b));
                if x == "-wal" {
                    (x1, x2) = (x1.map(without_salts), x2.map(without_salts));
                }
                assert!(x1 == x2, "{s:?}: the {x} file differs after {sql}");
            }
        }
    }
}
