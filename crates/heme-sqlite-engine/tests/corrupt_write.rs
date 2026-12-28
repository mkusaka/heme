//! Writes to damaged databases, write-ahead logs and rollback journals.
//!
//! Each case damages a small database in a repeatable way and runs one script on it. No case
//! may panic, hang or allocate without bound. The result, which is the output or the error, and
//! the bytes of the files afterwards must be those of Blood's `bsqlite`. A failed statement
//! must leave the database as it was. `GOLDEN` holds a hash of each result and its files.
//!
//! With `BSQLITE` set to Blood's program, the cases run through both programs instead and
//! are compared directly. `CORRUPT_CASES` and `CORRUPT_SEED` then choose how many and
//! which. `CORRUPT_PRINT=1` prints the results of Blood in the form of `GOLDEN`.
//! `CORRUPT_ONLY=1` runs the cases without Blood, which finds panics faster.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use heme_sqlite_engine::{Access, Database, Error, OwnedVal, error_text, execute_script};

/// No statement here needs more than this much memory at once.
const MAX_HEAP: usize = 256 << 20;
/// Nor this long, even on a busy machine and without optimization.
const MAX_TIME: Duration = Duration::from_secs(60);
const PAGE: usize = 512;

struct Measured;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed to the system allocator unchanged.
unsafe impl GlobalAlloc for Measured {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let now = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        // SAFETY: the caller's guarantees are passed on.
        unsafe { System.alloc(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        // SAFETY: the caller's guarantees are passed on.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static HEAP: Measured = Measured;

/// Splitmix64: the same cases on every machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("corrupt-write-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch directory");
        Scratch(dir)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn text(p: &Path) -> &str {
    p.to_str().expect("UTF-8 path")
}

/// `x.db` with its log or journal.
fn beside(db: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}{suffix}", text(db)))
}

#[derive(Clone, Default, PartialEq)]
struct Files {
    db: Vec<u8>,
    wal: Option<Vec<u8>>,
    journal: Option<Vec<u8>>,
}

impl Files {
    fn read(db: &Path) -> Files {
        Files {
            db: std::fs::read(db).unwrap_or_default(),
            wal: std::fs::read(beside(db, "-wal")).ok(),
            journal: std::fs::read(beside(db, "-journal")).ok(),
        }
    }

    fn write(&self, db: &Path) {
        std::fs::write(db, &self.db).expect("database");
        for (suffix, bytes) in [
            ("-wal", &self.wal),
            ("-journal", &self.journal),
            ("-shm", &None),
        ] {
            let p = beside(db, suffix);
            match bytes {
                Some(b) => std::fs::write(p, b).expect("sidecar"),
                None => drop(std::fs::remove_file(p)),
            }
        }
    }
}

type Outcome = Result<Vec<u8>, String>;

/// The output of a script, or the text of its error.
fn run(dir: &Scratch, db: &Path, sql: &str) -> Outcome {
    let out = dir.file("out");
    let f = File::create(&out).expect("output file");
    execute_script(text(db), sql, false, f.as_raw_fd()).map_err(|e| error_text(e).to_string())?;
    Ok(std::fs::read(&out).expect("output file"))
}

fn run_blood(program: &str, db: &Path, sql: &str) -> Outcome {
    let r = Command::new(program).arg(db).arg(sql).output();
    let r = r.expect("bsqlite");
    let err = String::from_utf8_lossy(&r.stderr);
    match r.status.code() {
        Some(0) => Ok(r.stdout),
        Some(1) => Err(err.trim().trim_start_matches("bsqlite: ").to_string()),
        // A trap in Blood. Any error will do here.
        _ => Err(format!("trap: {}", err.trim())),
    }
}

fn digest(r: &Outcome, files: &Files) -> u32 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |b: &[u8]| {
        for c in b {
            h = (h ^ u64::from(*c)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        h = h.wrapping_mul(31).wrapping_add(b.len() as u64);
    };
    match r {
        Ok(out) => eat(out),
        Err(e) => eat(format!("error: {e}").as_bytes()),
    }
    eat(&files.db);
    for side in [&files.wal, &files.journal] {
        eat(&[u8::from(side.is_some())]);
    }
    (h ^ h >> 32) as u32
}

const PLAIN: &str = "
    CREATE TABLE t(a INTEGER PRIMARY KEY, b TEXT, c REAL, d BLOB);
    CREATE TABLE u(k TEXT PRIMARY KEY, v, w INT DEFAULT 7) WITHOUT ROWID;
    CREATE TABLE s(id INTEGER PRIMARY KEY AUTOINCREMENT, n TEXT NOT NULL UNIQUE CHECK(length(n) < 900));
    CREATE TABLE p(id INTEGER PRIMARY KEY, name TEXT UNIQUE);
    CREATE TABLE q(id INTEGER PRIMARY KEY, pid REFERENCES p(id) ON DELETE CASCADE ON UPDATE CASCADE, h TEXT);
    CREATE TABLE log(m TEXT, n INT);
    CREATE TRIGGER ta AFTER INSERT ON q BEGIN INSERT INTO log VALUES('i', new.id); END;
    CREATE TRIGGER tb BEFORE DELETE ON p BEGIN INSERT INTO log VALUES('d', old.id); END;
    CREATE VIEW vw AS SELECT id, name FROM p;
    CREATE TRIGGER tv INSTEAD OF INSERT ON vw BEGIN INSERT INTO p(name) VALUES(new.name); END;";

const PLAIN_INDEXES: &str = "
    CREATE INDEX t_b ON t(b);
    CREATE UNIQUE INDEX t_ca ON t(c, a);
    CREATE INDEX q_p ON q(pid) WHERE h IS NOT NULL;";

/// Tables with constraints, triggers and indexes, long values on overflow pages, and pages on
/// the freelist.
fn plain_script() -> String {
    let mut s = format!("PRAGMA page_size=512;{PLAIN} BEGIN;\n");
    let mut r = Rng(3);
    for i in 1..=80 {
        let b = r.pick(&["ab", "cd", "", "alpha", "a longer text than the others"]);
        let d = "a7".repeat(r.pick(&[0, 3, 40, 700, 1500]));
        s += &format!(
            "INSERT INTO t VALUES({}, '{b}{i}', {}.5, x'{d}');\n",
            i * 3,
            i % 13
        );
        let (k, v) = (
            "z".repeat(r.pick(&[0, 0, 100, 700])),
            r.pick(&["NULL", "1", "2.5", "'t'"]),
        );
        s += &format!("INSERT INTO u VALUES('k{i:03}{k}', {v}, {i});\n");
        s += &format!(
            "INSERT INTO s(n) VALUES('n{i}{}');\n",
            "y".repeat(r.below(40))
        );
        if i <= 30 {
            s += &format!("INSERT INTO p VALUES({i}, 'name{i}');\n");
        }
        let h = r.pick(&["NULL", "'h'", "'a longer text'"]);
        s += &format!("INSERT INTO q VALUES({i}, {}, {h});\n", i % 30 + 1);
    }
    s + PLAIN_INDEXES + "DELETE FROM t WHERE a % 4 = 0; DELETE FROM s WHERE id % 3 = 0; COMMIT;"
}

/// Full-text indexes of each kind that the engine writes, with several segments and tombstones.
fn text_script() -> String {
    let mut s = String::from(
        "PRAGMA page_size=512;
        CREATE TABLE src(id INTEGER PRIMARY KEY, x TEXT);
        CREATE VIRTUAL TABLE f USING fts5(a, b);
        CREATE VIRTUAL TABLE g USING fts5(z, tokenize=porter);
        CREATE VIRTUAL TABLE e USING fts5(body, content='', contentless_delete=1);
        CREATE TRIGGER sa AFTER INSERT ON src BEGIN INSERT INTO f(rowid, a) VALUES(new.id, new.x); END;\n",
    );
    let mut r = Rng(5);
    let all = [
        "alpha", "beta", "running", "runner", "hello", "world", "the", "quick",
    ];
    let words = |r: &mut Rng, n| (0..n).map(|_| r.pick(&all)).collect::<Vec<_>>().join(" ");
    for part in 0..7 {
        s += "BEGIN;\n";
        for i in 0..9 {
            let id = part * 9 + i + 1;
            s += &format!(
                "INSERT INTO f VALUES('{} w{id}', '{}');\n",
                words(&mut r, 6),
                words(&mut r, 2)
            );
            s += &format!("INSERT INTO g VALUES('{}');\n", words(&mut r, 4));
            s += &format!(
                "INSERT INTO e(rowid, body) VALUES({id}, '{}');\n",
                words(&mut r, 5)
            );
        }
        s += "COMMIT;\n";
    }
    for id in [6, 12, 18, 40] {
        s += &format!(
            "DELETE FROM f WHERE rowid = {id}; DELETE FROM e WHERE rowid = {};\n",
            id + 1
        );
    }
    s
}

const WRITES: &[&str] = &[
    "INSERT INTO t(b, c, d) VALUES('new', 1.5, zeroblob(900))",
    "INSERT INTO t VALUES(7, 'mid', 3, x'00')",
    "INSERT OR REPLACE INTO t VALUES(9, 'again', 4.5, zeroblob(3000))",
    "INSERT INTO t VALUES(15, 'c', 1, NULL) ON CONFLICT(a) DO UPDATE SET b = excluded.b || b",
    "INSERT INTO t(b, c) SELECT b, c FROM t",
    "UPDATE t SET b = 'x' WHERE a = 63",
    "UPDATE t SET b = b || 'x', c = c + 1",
    "UPDATE t SET d = zeroblob(700) WHERE a < 60",
    "UPDATE t SET a = a + 1000 WHERE a > 100",
    "UPDATE t SET c = 2.5 WHERE b > 'b'",
    "DELETE FROM t WHERE a = 3",
    "DELETE FROM t WHERE a > 90",
    "DELETE FROM t WHERE b LIKE '%text%'",
    "DELETE FROM t",
    "INSERT INTO u VALUES('k0405', 5, 1)",
    "UPDATE u SET v = zeroblob(600) WHERE k > 'k05'",
    "UPDATE u SET w = w + 1",
    "DELETE FROM u WHERE k < 'k03'",
    "DELETE FROM u",
    "INSERT INTO s(n) VALUES('fresh')",
    "INSERT INTO s(n) SELECT 'm' || a FROM t",
    "UPDATE s SET n = n || '!'",
    "DELETE FROM s WHERE id % 2",
    "INSERT INTO q(pid, h) VALUES(3, 'x')",
    "INSERT INTO q(pid, h) SELECT id, name FROM p",
    "INSERT INTO vw(name) VALUES('through a view')",
    "DELETE FROM p WHERE id = 4",
    "PRAGMA foreign_keys=ON; DELETE FROM p WHERE id < 9",
    "PRAGMA foreign_keys=ON; UPDATE p SET id = id + 500",
    "INSERT INTO p(name) VALUES('name3') ON CONFLICT(name) DO UPDATE SET name = 'nn'",
    "DELETE FROM q",
    "INSERT INTO log SELECT name, id FROM p",
    "BEGIN; INSERT INTO t(b) VALUES('q'); UPDATE u SET w = 0; DELETE FROM s WHERE id < 20; COMMIT",
    "BEGIN; DELETE FROM t WHERE a < 100; ROLLBACK; INSERT INTO t(b) VALUES('r')",
    "SAVEPOINT x; DELETE FROM t; ROLLBACK TO x; RELEASE x; INSERT INTO s(n) VALUES('after')",
    "CREATE INDEX nx ON t(c, b)",
    "CREATE TABLE nt AS SELECT * FROM t",
    "CREATE TABLE z(a, b); INSERT INTO z SELECT a, b FROM t",
    "DROP TABLE t",
    "DROP INDEX t_b",
    "ALTER TABLE t ADD COLUMN zz DEFAULT 5",
    "ALTER TABLE t DROP COLUMN d",
    "ALTER TABLE t RENAME TO tt",
    "REINDEX",
    "VACUUM",
    "PRAGMA user_version=9",
    "PRAGMA journal_mode=WAL; INSERT INTO s(n) VALUES('w')",
];

const TEXT_WRITES: &[&str] = &[
    "INSERT INTO f(a, b) VALUES('hello new world', 'beta')",
    "INSERT INTO f(rowid, a) VALUES(12, 'again')",
    "INSERT INTO f(rowid, a) VALUES(500, 'far away')",
    "INSERT INTO g(z) VALUES('runs ran running')",
    "INSERT INTO e(rowid, body) VALUES(700, 'quick')",
    "INSERT INTO f(a) VALUES(printf('%.*c', 2000, 'x'))",
    "INSERT INTO f(a) SELECT x FROM src",
    "INSERT INTO src(x) VALUES('from a trigger')",
    "DELETE FROM f WHERE rowid = 5",
    "DELETE FROM g WHERE rowid = 40",
    "DELETE FROM e WHERE rowid = 3",
    "DELETE FROM e WHERE rowid = 55",
    "UPDATE f SET a = 'changed' WHERE rowid = 9",
    "UPDATE g SET z = 'changed' WHERE rowid = 20",
    "SELECT rowid FROM f WHERE f MATCH 'alpha'",
    "SELECT rowid FROM g WHERE g MATCH 'run'",
    "SELECT count(*) FROM e WHERE e MATCH 'hel* world'",
    "SELECT rowid FROM f WHERE f MATCH '\"the quick\"'",
    "BEGIN; INSERT INTO f VALUES('one', 'two'); INSERT INTO e(rowid, body) VALUES(90, 'three'); COMMIT",
    "BEGIN; DELETE FROM f WHERE rowid = 2; ROLLBACK; INSERT INTO f(a) VALUES('x')",
    "DROP TABLE f",
    "DROP TABLE e",
    "VACUUM",
    "INSERT INTO g VALUES('a'); INSERT INTO g VALUES('b'); INSERT INTO g VALUES('c'); INSERT INTO g VALUES('d'); INSERT INTO g VALUES('e'); INSERT INTO g VALUES('f')",
];

fn put(d: &mut [u8], at: usize, b: &[u8]) {
    if let Some(to) = at.checked_add(b.len()).and_then(|end| d.get_mut(at..end)) {
        to.copy_from_slice(b);
    }
}

fn be16(d: &[u8], at: usize) -> usize {
    d.get(at..at + 2)
        .map_or(0, |b| usize::from(b[0]) << 8 | usize::from(b[1]))
}

/// The byte after the varint at `at`.
fn past_varint(d: &[u8], at: usize) -> usize {
    let long = d[at.min(d.len())..].iter().take(8);
    at + 1 + long.take_while(|b| **b >= 0x80).count()
}

/// Changes one thing, somewhere that matters more often than chance.
fn damage(d: &mut Vec<u8>, r: &mut Rng) {
    let n = d.len() / PAGE;
    let p = r.below(n);
    let base = p * PAGE;
    let h = base + if p == 0 { 100 } else { 0 };
    let leaf = matches!(d[h], 10 | 13);
    let count = be16(d, h + 3);
    let array = h + if leaf { 8 } else { 12 };
    let valid = matches!(d[h], 2 | 5 | 10 | 13) && (1..PAGE / 2 - 60).contains(&count);
    // A pointer to a cell, and the cell.
    let cell = |r: &mut Rng, d: &[u8]| {
        let at = array + 2 * r.below(count);
        (at, (base + be16(d, at)).min(d.len() - 24))
    };
    let page = |r: &mut Rng| {
        let all = [
            0,
            1,
            2,
            p + 1,
            n,
            n + 1,
            1 + r.below(n),
            0x7fff_ffff,
            0xffff_ffff,
        ];
        (r.pick(&all) as u32).to_be_bytes()
    };
    let any = r.next() as u8;
    let edge = r.pick(&[0, 1, 2, 9, 10, 11, 12, 13, 0x7f, 0x80, 0xff, any]);
    match r.below(20) {
        0 => {
            let at = base + r.below(PAGE);
            d[at] ^= 1 << r.below(8);
        }
        1 => d[base + r.below(PAGE)] = any,
        // The header of the page: first free block, cells, start of the cells, fragments.
        2 | 3 => {
            let at = h + r.pick(&[1, 3, 5]);
            let old = be16(d, at);
            let all = [
                0,
                1,
                old + 1,
                old.wrapping_sub(1),
                old + 200,
                0xffff,
                PAGE,
                PAGE - 1,
                PAGE / 2,
            ];
            put(d, at, &(r.pick(&all) as u16).to_be_bytes());
        }
        4 => d[h + 7] = edge,
        5 if valid => {
            let at = cell(r, d).0;
            let off = [0, 1, PAGE - 1, PAGE - 3, PAGE, 0xffff, r.below(PAGE)];
            put(d, at, &(r.pick(&off) as u16).to_be_bytes());
        }
        6 if valid && !leaf => {
            let at = cell(r, d).1;
            put(d, at, &page(r));
        }
        7 if !leaf => put(d, h + 8, &page(r)),
        // Cells: their length, row number, record header and overflow page.
        8..=10 if valid => {
            let c = cell(r, d).1 + if leaf { 0 } else { 4 };
            let mut at = past_varint(d, c);
            match r.below(6) {
                0 => put(d, c, &[edge]),
                1 => put(d, c, &[0xff; 9]),
                2 => put(d, at, &[edge]),
                3 => {
                    let end = c + 20 + r.below(PAGE - 30);
                    put(d, end, &page(r));
                }
                k => {
                    if d[h] == 13 {
                        at = past_varint(d, at);
                    }
                    let at = if k == 4 { at } else { at + 1 + r.below(5) };
                    put(d, at, &[edge]);
                }
            }
        }
        // The contents of a record, which full-text segments and counters live in.
        11..=14 if valid => {
            let at = cell(r, d).1 + 4 + r.below(60);
            put(d, at, &[edge]);
        }
        // The first page: sizes, versions, freelist, schema, vacuum and encoding.
        15 => {
            let at = r.pick(&[28, 28, 32, 32, 36, 36, 24, 40, 44, 52, 56, 64, 92]);
            put(d, at, &page(r));
        }
        16 => d[r.pick(&[0, 16, 17, 18, 19, 20, 21, 22, 23])] = edge,
        // A page of the freelist, or of an overflow chain.
        17 => {
            let at = base + 4 * r.below(6);
            put(d, at, &page(r));
        }
        18 => {
            let cut = [
                d.len() - PAGE,
                d.len() - 1 - r.below(PAGE),
                PAGE + r.below(d.len() - PAGE),
            ];
            d.truncate(r.pick(&cut));
        }
        // Another page of the file in place of this one.
        _ if p > 0 => {
            let from = PAGE * (1 + r.below(n - 1));
            d.copy_within(from..from + PAGE, base);
        }
        _ => {}
    }
}

/// Changes the values of a row and leaves the row itself well formed, so that the check of the
/// whole file passes. Segments of full-text indexes and the counters of AUTOINCREMENT live there.
fn damage_values(d: &mut [u8], r: &mut Rng) {
    for _ in 0..200 {
        let base = PAGE * (1 + r.below(d.len() / PAGE - 1));
        let count = be16(d, base + 3);
        if d[base] != 13 || !(1..PAGE / 2).contains(&count) {
            continue;
        }
        let cell = base + be16(d, base + 8 + 2 * r.below(count));
        let header = past_varint(d, past_varint(d, cell));
        let body = header + usize::from(d[header]);
        // Longer rows go on past this page anyway.
        let length = match usize::from(d[cell]) {
            n @ 0..0x80 => n,
            n => (n & 0x7f) << 7 | usize::from(d[cell + 1] & 0x7f),
        };
        let end = (header + length).min(base + PAGE);
        if body >= end {
            continue;
        }
        let near = r.below(end - body);
        let at = body
            + if r.below(2) == 0 {
                near.min(r.below(12))
            } else {
                near
            };
        let any = r.next() as u8;
        let next = d[at].wrapping_add(1);
        match r.below(8) {
            0 => d[at..end].fill(r.pick(&[0, 0xff, 0x80])),
            1 => put(
                d,
                at.min(end.saturating_sub(9)).max(body),
                &[0xff; 9][..9.min(end - body)],
            ),
            2 => d[at] ^= 1 << r.below(8),
            _ => d[at] = r.pick(&[0, 1, 2, 3, 4, 0x7f, 0x80, 0xff, any, next]),
        }
        return;
    }
}

/// The checksum of a log, over pairs of little-endian words.
fn wal_sum(b: &[u8], (mut x, mut y): (u32, u32)) -> (u32, u32) {
    for w in b.as_chunks::<8>().0 {
        let word = |i: usize| u32::from_le_bytes([w[i], w[i + 1], w[i + 2], w[i + 3]]);
        x = x.wrapping_add(word(0)).wrapping_add(y);
        y = y.wrapping_add(word(4)).wrapping_add(x);
    }
    (x, y)
}

/// Recomputes every checksum of a log, so that only the damage inside it can be noticed.
fn sign_wal(w: &mut [u8]) {
    if w.len() < 32 {
        return;
    }
    let mut sum = wal_sum(&w[..24], (0, 0));
    let bytes = |(x, y): (u32, u32)| [x.to_be_bytes(), y.to_be_bytes()].concat();
    put(w, 24, &bytes(sum));
    for f in w[32..].as_chunks_mut::<{ 24 + PAGE }>().0 {
        sum = wal_sum(&f[24..], wal_sum(&f[..8], sum));
        put(f, 16, &bytes(sum));
    }
}

/// A log that holds some pages of `d`, the last frame of each transaction with the size.
fn wal_of(d: &[u8], r: &mut Rng) -> Vec<u8> {
    let n = d.len() / PAGE;
    let mut w = vec![];
    for x in [
        0x377f_0682,
        3_007_000,
        PAGE as u32,
        0,
        0x1234_5678,
        0x9abc_def0,
        0,
        0,
    ] {
        w.extend(x.to_be_bytes());
    }
    let frames = 1 + r.below(12);
    for i in 0..frames {
        let p = r.below(n);
        let commit = if i + 1 == frames || r.below(3) == 0 {
            n as u32
        } else {
            0
        };
        for x in [p as u32 + 1, commit, 0x1234_5678, 0x9abc_def0, 0, 0] {
            w.extend(x.to_be_bytes());
        }
        w.extend(&d[p * PAGE..(p + 1) * PAGE]);
    }
    sign_wal(&mut w);
    w
}

fn damage_wal(w: &mut Vec<u8>, n: usize, r: &mut Rng) {
    let frame = 24 + PAGE;
    let f = 32 + frame * r.below((w.len() - 32) / frame);
    let all = [
        0,
        1,
        2,
        n,
        n + 1,
        1 + r.below(n),
        0x7fff_ffff,
        0xffff_ffff,
        1 << 20,
    ];
    let word = (r.pick(&all) as u32).to_be_bytes();
    match r.below(8) {
        0 => {
            let cut = [0, 1, 31, 32, 56, f, f + 24, f + 100, r.below(w.len())];
            w.truncate(r.pick(&cut));
            return;
        }
        1 => put(w, 4 * r.below(8), &word),
        2 => put(
            w,
            8,
            &(r.pick(&[0u32, 1, 256, 1024, 65_536, 3]).to_be_bytes()),
        ),
        3 | 4 => put(w, f + r.pick(&[0, 4, 4, 8, 16]), &word),
        _ => {
            let any = r.below(PAGE);
            let at = f + 24 + r.pick(&[0, 1, 3, 5, 8, 28, 32, 36, 100, 103, 105, any]);
            let b = r.next() as u8;
            put(w, at.min(f + frame - 1), &[r.pick(&[0, 1, 0xff, b])]);
        }
    }
    if r.below(4) != 0 {
        sign_wal(w);
    }
}

/// A hot journal: `d` is the database before it, some of whose pages the journal restores.
fn journal_of(d: &[u8], r: &mut Rng) -> Vec<u8> {
    let n = d.len() / PAGE;
    let nonce = 0x0102_0304u32;
    let count = 1 + r.below(9);
    let mut j = vec![0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7];
    for x in [count as u32, nonce, n as u32, 512, PAGE as u32] {
        j.extend(x.to_be_bytes());
    }
    j.resize(512, 0);
    let first = r.below(n);
    for i in 0..count {
        let p = (first + i) % n;
        let b = &d[p * PAGE..(p + 1) * PAGE];
        j.extend((p as u32 + 1).to_be_bytes());
        j.extend(b);
        let sum = (1..PAGE - 199)
            .rev()
            .step_by(200)
            .fold(nonce, |s, i| s.wrapping_add(b[i].into()));
        j.extend(sum.to_be_bytes());
    }
    j
}

fn damage_journal(j: &mut Vec<u8>, n: usize, r: &mut Rng) {
    let all = [
        0,
        1,
        2,
        n,
        n + 1,
        512,
        513,
        1024,
        65_536,
        0x7fff_ffff,
        0xffff_ffff,
        1 << 20,
    ];
    let word = (r.pick(&all) as u32).to_be_bytes();
    let record = 512 + (PAGE + 8) * r.below((j.len() - 512) / (PAGE + 8));
    match r.below(8) {
        0 => {
            let cut = [
                0,
                1,
                27,
                28,
                511,
                512,
                513,
                record,
                record + 4,
                r.below(j.len()),
            ];
            j.truncate(r.pick(&cut));
        }
        1..=4 => put(j, r.pick(&[0, 8, 8, 12, 16, 16, 20, 20, 24, 24]), &word),
        5 => put(j, record, &word),
        6 => put(j, record + 4 + PAGE, &word),
        _ => j[record + 4 + r.below(PAGE)] ^= 1 << r.below(8),
    }
}

struct Cases {
    dir: Scratch,
    plain: Vec<u8>,
    text: Vec<u8>,
    seed: u64,
}

/// One case: the files, and the script that runs on them.
struct Case {
    before: Files,
    sql: &'static str,
    /// A log or a journal may change the database before the script fails.
    recovers: bool,
}

impl Cases {
    fn new(name: &str, seed: u64) -> Cases {
        let dir = Scratch::new(name);
        let make = |name: &str, script: String| {
            let db = dir.file(name);
            run(&dir, &db, &script).expect("fixture");
            std::fs::read(&db).expect("fixture")
        };
        let (plain, text) = (make("plain", plain_script()), make("text", text_script()));
        Cases {
            dir,
            plain,
            text,
            seed,
        }
    }

    fn make(&self, i: usize) -> Case {
        let mut r = Rng(self.seed.wrapping_mul(1 << 32).wrapping_add(i as u64));
        let full_text = i % 3 == 2;
        let whole = if full_text { &self.text } else { &self.plain };
        let sql = if full_text {
            r.pick(TEXT_WRITES)
        } else {
            r.pick(WRITES)
        };
        let mut before = Files {
            db: whole.clone(),
            ..Files::default()
        };
        let n = whole.len() / PAGE;
        let kind = r.below(10);
        match kind {
            0 | 1 => {
                let mut w = wal_of(whole, &mut r);
                damage_wal(&mut w, n, &mut r);
                before.wal = Some(w);
                put(&mut before.db, 18, &[2, 2]);
            }
            2 => {
                let mut j = journal_of(whole, &mut r);
                damage_journal(&mut j, n, &mut r);
                before.journal = Some(j);
            }
            _ => {}
        }
        if kind > 2 && r.below(if full_text { 2 } else { 6 }) == 0 {
            for _ in 0..r.pick(&[1, 1, 2, 4]) {
                damage_values(&mut before.db, &mut r);
            }
        } else if kind > 2 || r.below(5) == 0 {
            for _ in 0..r.pick(&[1, 1, 1, 2, 3]) {
                if before.db.len() < 2 * PAGE {
                    break;
                }
                damage(&mut before.db, &mut r);
            }
        }
        Case {
            before,
            sql,
            recovers: kind < 3,
        }
    }

    /// Runs one case within its limits.
    fn check(&self, i: usize) -> (Case, Outcome, Files) {
        let case = self.make(i);
        let db = self.dir.file("damaged.db");
        case.before.write(&db);
        PEAK.store(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
        let start = Instant::now();
        let r = run(&self.dir, &db, case.sql);
        let peak = PEAK.load(Ordering::Relaxed);
        let after = Files::read(&db);
        let what = format!("case {i}: {}", case.sql);
        assert!(start.elapsed() < MAX_TIME, "{what}: {:?}", start.elapsed());
        assert!(peak < MAX_HEAP, "{what}: {peak} bytes");
        if r.is_err() && !case.recovers && !case.sql.contains(';') {
            assert!(after == case.before, "{what}: failed and changed the files");
        }
        (case, r, after)
    }
}

fn number(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |v| v.parse().expect("a number"))
}

fn show(r: &Outcome) -> String {
    match r {
        Ok(b) => format!(
            "{} bytes: {:?}",
            b.len(),
            String::from_utf8_lossy(&b[..b.len().min(200)])
        ),
        Err(e) => format!("error: {e}"),
    }
}

#[test]
fn damaged_databases_are_written_as_blood_does() {
    let Ok(blood) = std::env::var("BSQLITE") else {
        let cases = Cases::new("golden", number("CORRUPT_SEED", 1));
        if std::env::var_os("CORRUPT_ONLY").is_some() {
            for i in 0..number("CORRUPT_CASES", 1_000) as usize {
                let r = std::panic::catch_unwind(|| cases.check(i));
                if r.is_err() {
                    println!("PANIC in case {i}: {}", cases.make(i).sql);
                }
            }
            return;
        }
        for (i, want) in GOLDEN.iter().enumerate() {
            let (case, r, after) = cases.check(i);
            assert_eq!(
                digest(&r, &after),
                *want,
                "case {i}: {}: {}",
                case.sql,
                show(&r)
            );
        }
        return;
    };
    let cases = Cases::new("live", number("CORRUPT_SEED", 1));
    let print = std::env::var_os("CORRUPT_PRINT").is_some();
    let n = number("CORRUPT_CASES", 1_000) as usize;
    let (mut errors, mut traps, mut wrong) = (0, 0, vec![]);
    let db = cases.dir.file("blood.db");
    for i in 0..n {
        let (case, r, after) = cases.check(i);
        case.before.write(&db);
        let want = run_blood(&blood, &db, case.sql);
        let left = Files::read(&db);
        if print {
            println!("GOLDEN {}", digest(&want, &left));
        }
        errors += usize::from(want.is_err());
        let trap = want.as_ref().is_err_and(|e| e.starts_with("trap"));
        traps += usize::from(trap);
        let same = digest(&r, &after) == digest(&want, &left);
        if if trap { r.is_ok() } else { r != want || !same } {
            let files = if r == want { " (files differ)" } else { "" };
            let (want, r) = (show(&want), show(&r));
            wrong.push(format!(
                "case {i}: {}{files}\n  Blood {want}\n  here  {r}",
                case.sql
            ));
        }
    }
    println!(
        "{n} cases, {errors} errors in Blood, {traps} of them traps, {} differ",
        wrong.len()
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The connection interface keeps a transaction open across failures. Whatever fails in it,
/// rolling back must leave the files as they were. Every other connection trusts the file, so
/// the damage gets past the check that a writer does first.
#[test]
fn a_transaction_that_fails_on_damage_rolls_back_to_the_same_bytes() {
    let cases = Cases::new("api", number("CORRUPT_SEED", 1));
    let db = cases.dir.file("damaged.db");
    let (mut failed, mut opened) = (0, 0);
    for i in 0..number("CORRUPT_CASES", 300) as usize {
        let mut case = cases.make(i);
        if case.recovers {
            continue;
        }
        case.before.wal = None;
        case.before.write(&db);
        let open = match i % 2 {
            0 => Database::open_writer,
            _ => Database::open_writer_trusted,
        };
        let Ok(mut c) = open(text(&db), text(&cases.dir.0)) else {
            continue;
        };
        opened += 1;
        let full_text = i % 3 == 2;
        let mut ok = c.exec("BEGIN").is_ok();
        for k in 0..6i64 {
            let r = if full_text {
                c.exec_params(
                    "INSERT INTO f(rowid, a) VALUES(?1, 'some words')",
                    &[OwnedVal::Int(900 + k)],
                )
            } else if k % 2 == 0 {
                c.exec_params(
                    "UPDATE t SET c = c + 1, b = 'z' WHERE a = ?1",
                    &[OwnedVal::Int(3 + 30 * k)],
                )
            } else {
                c.exec_params("INSERT INTO s(n) VALUES(?1)", &[OwnedVal::Int(5_000 + k)])
            };
            ok &= r.is_ok();
        }
        ok &= c.exec(case.sql).is_ok();
        failed += usize::from(!ok);
        let _ = c.exec("ROLLBACK");
        c.close();
        let after = Files::read(&db);
        assert!(
            after == case.before,
            "case {i}: {}: changed after a rollback",
            case.sql
        );
        // Committed to a file that was trusted wrongly, the same work must only not panic.
        if let Ok(mut c) = open(text(&db), text(&cases.dir.0)) {
            let _ = c.exec("UPDATE t SET b = b || 'y' WHERE a > 20");
            let _ = c.exec("INSERT INTO f(a) VALUES('committed')");
            let _ = c.exec(case.sql);
            let _ = c.exec("DELETE FROM s WHERE id > 5");
            c.close();
        }
    }
    println!("{failed} of {opened} transactions failed");
    assert!(failed > 0 && failed < opened, "{failed} of {opened} failed");
}

/// A private database starts from bytes in memory. The same damage gives the same answers there
/// as in a file, apart from what a log or the operating system adds.
#[test]
fn a_damaged_image_in_memory_answers_as_the_file_does() {
    let cases = Cases::new("memory", number("CORRUPT_SEED", 1));
    let db = cases.dir.file("damaged.db");
    let (mut good, mut bad) = (0, 0);
    for i in 0..number("CORRUPT_CASES", 300) as usize {
        let case = cases.make(i);
        // VACUUM and the journal mode need a file.
        if case.recovers || case.sql.contains("VACUUM") || case.sql.contains("PRAGMA") {
            continue;
        }
        case.before.write(&db);
        let ran = |c: Result<Database, _>| {
            let mut c = c.map_err(|e| error_text(e).to_string())?;
            let r = c
                .exec(case.sql)
                .map(|_| ())
                .map_err(|e| error_text(e).to_string());
            c.close();
            r
        };
        let file = ran(Database::open_writer(text(&db), text(&cases.dir.0)));
        let memory = ran(Database::open_memory(&case.before.db, Access::Exclusive));
        *(if memory.is_ok() { &mut good } else { &mut bad }) += 1;
        // Only a file may be longer than its header says.
        let cut = memory
            .as_ref()
            .is_err_and(|e| e == &error_text(Error::Truncated));
        assert!(
            cut || memory == file,
            "case {i}: {}: {memory:?}, {file:?}",
            case.sql
        );
    }
    assert!(good > 0 && bad > 0, "{good} good, {bad} bad");
}

#[rustfmt::skip]
const GOLDEN: &[u32] = &[
    0xd033d0d1, 0x466bf3c9, 0x3d8a7421, 0xdd313841, 0x896d9e43, 0x3d7b7626, 0x46c9d040, 0x5c0048d9,
    0xeeba5cd1, 0xc24274b8, 0xcd966a15, 0x05988dbe, 0xc6d9883e, 0xe88e869f, 0xb2e4fad2, 0x0ddffa11,
    0xb3c2cf4b, 0x05988dbe, 0xf5e4c8eb, 0x3b9e6469, 0x2de4b4b2, 0x9e67f240, 0x4b08d79d, 0x143fd1cf,
    0xd1d6807a, 0xe7d9d764, 0x51732bfc, 0x736cd0e5, 0x790513ba, 0x38aab87d, 0x1bd32f1d, 0xd3e38013,
    0x39440af5, 0x7fb00d71, 0xa5ddb1e0, 0x91c3bfaa, 0x76d97bf2, 0x77a25d4e, 0xf4a1ea5f, 0xb7f4150e,
    0x0d217788, 0xb14f5f62, 0x7763ee53, 0x0985bb51, 0x25a5bbd8, 0x2728c0d3, 0xe74d8346, 0x32f31285,
    0xbdedbff8, 0x65ebbc22, 0x80b66ab1, 0x99d4587f, 0xff53c1ea, 0x34b53bde, 0x55f11a02, 0x5df77ef2,
    0x282fc727, 0xd3e38013, 0xd3e38013, 0x8c230f05, 0x4a4f3490, 0xeada3de9, 0xeeba5cd1, 0x201de0e4,
    0xf0428de3, 0x52b865cc, 0xd27930af, 0x4da573f4, 0xee3aac6a, 0x14c2ddc9, 0xea65e723, 0xb4f1bd3d,
    0x2b9fe134, 0xd55abdf2, 0x7228c5fa, 0x33c0ac8a, 0xef0a25ad, 0x64c433b1, 0x86ee5dfa, 0x99337f48,
    0xb17326e4, 0xd252090b, 0x05bf9f2f, 0x7377f78d, 0x9661186f, 0xbb48e27b, 0xbd6142e8, 0xd2aa7afd,
    0x3c3446ff, 0xc09d6f19, 0xaa21507a, 0xef0a25ad, 0x7377f78d, 0xd3e38013, 0x89ea8a20, 0x5b4177ed,
    0xdda82e7d, 0x46dfa4c3, 0x249e78bf, 0xf14dc95c, 0x2597c075, 0x79b58432, 0x9d9c9f7f, 0x1e4a8db7,
    0xfa6bbec9, 0xf3d3d160, 0xc98ee174, 0xccd060a6, 0x65874d91, 0x02f8eb66, 0x859d75fa, 0xef0a25ad,
    0x2f86bf45, 0x2a591083, 0xd62e3641, 0xa72986d5, 0x5ec8ee12, 0x6c6ad10e, 0x346e7169, 0xd9875b02,
    0xf01f92bc, 0x56778951, 0xecd3e037, 0x25d1d318, 0x4175ebaf, 0x01ac5cb4, 0x98abb0f0, 0x1221b9f9,
    0xa654cf45, 0xcb97d2b2, 0xe1d191ed, 0x636449c7, 0x75649a3d, 0xe2c565be, 0xeeba5cd1, 0x978dfb38,
    0xc8b8fcea, 0x5c2fc444, 0x7fb00d71, 0x3dd89b13, 0xec390ec9, 0x618b8d8c, 0x2a081e73, 0xeeba5cd1,
    0xffb04688, 0x50275046, 0x10cdc969, 0x763495e3, 0x22d0887d, 0x2d280e8c, 0xfe31fd23, 0x6ddadd92,
    0xc7e8cdef, 0x9d04c69a, 0x1c99dbb5, 0x5e22ee8e, 0x9ed1977d, 0xa5bf150d, 0x1bb8dddb, 0x742a0ba8,
    0x228d3431, 0xca04285f, 0xea0b3efa, 0xf4edf8e6, 0x0feb86aa, 0x5bdd3de6, 0xc5609349, 0x7377f78d,
    0x2d674bcf, 0x07cafea6, 0x4be1e168, 0xf2396a9f, 0x4dae1f89, 0x67c3a686, 0x916f827e, 0xcd1f19a5,
    0xde75185e, 0x79b584fb, 0x02f8eb66, 0xdc19c4d9, 0xa1e713e0, 0x00c8a982, 0x7145c854, 0xb077296a,
    0x7484571c, 0xeeba5cd1, 0x6bb47bca, 0xaa6eb72b, 0x66f74e48, 0xd01ead40, 0xd940ce1a, 0xfd606446,
    0xd46d4ea7, 0x7098d06b, 0xd6741c67, 0x3566ba57, 0xf1589651, 0x734b98d8, 0x6483808c, 0xef0a25ad,
    0x64dc7b48, 0xe22feec1, 0xe1234264, 0x197ba8d4, 0xb0951e6b, 0xef0a25ad, 0x0334b495, 0xbbb666ba,
    0x3e031ced, 0x03fadefd, 0xbc36cbea, 0x2a5b72e5, 0x157220c4, 0xef0a25ad, 0x904a2f98, 0xe4b39bd3,
    0x68844ee5, 0x8dc7913f, 0x7344732d, 0xbcadee4b, 0x24f9a3e5, 0x3192db5e, 0x5238f5c1, 0x3e66a74a,
    0xb21256be, 0xa7ac8ae6, 0xf3294c08, 0xb19ce3f4, 0x3507f370, 0x437f470f, 0xf32ce033, 0x81bbbd3d,
    0x06604032, 0xa2746f3c, 0xc1639f91, 0x7ab9e085, 0x6c0f2057, 0xbdedbff8, 0xef0a25ad, 0x47819d64,
    0x3897bdba, 0x63c6aea7, 0xd64c00f2, 0x544f599b, 0x80965174, 0x39dabea8, 0x44729689, 0x6e95b245,
    0x4e131d18, 0x138455f6, 0x8882d111, 0x769b5b95, 0xc47cf1f8, 0x0df19cea, 0x82915c4c, 0xbfe5f242,
    0xe3791911, 0x7408addd, 0xc75b1410, 0x3c3355a6, 0xeeba5cd1, 0x788cdd0b, 0xef0a25ad, 0x46901e7f,
    0x713b6172, 0x268263a2, 0x1939623a, 0x5c473cd6, 0x036120ea, 0xa479faec, 0xf918f207, 0xc22dd642,
    0x8bb868e6, 0xcd38da03, 0xb231d9f3, 0x1b92caa1, 0xe0ad5083, 0xea40b5d8, 0x779985aa, 0xb21d2b26,
    0x16133016, 0x79b58432, 0x3507f370, 0x63c7269d, 0x9dec205c, 0x434a5263, 0xd3e38013, 0x0e77ce3e,
    0x4ce94be9, 0xaf9b9b30, 0xcbbf86d8, 0x86070f0d, 0xea19c541, 0xaace642a, 0x67ef65fe, 0x1333ce65,
    0xa8d27a3c, 0x487a34c5, 0x3e01380c, 0x7897acf1, 0x0df19cea, 0xef0a25ad, 0x7377f78d, 0xbdedbff8,
    0x04b0521a, 0x870807ef, 0x5050adcb, 0xa92bcd72, 0x17b3402c, 0x4c32af54, 0x3cabb9d1, 0x8ff65d34,
    0x3082b9fb, 0x2c5bed66, 0x713c0a32, 0xe2d4d664, 0x4f20f347, 0x027f702c, 0xaffa9afe, 0x18c97bfb,
    0xeeba5cd1, 0xf85f2e08, 0x434be411, 0x579a3e6c, 0xaef99685, 0xc604fcca, 0x1be1c391, 0x9284025e,
    0xa051db16, 0xd6d16396, 0x9610ee1d, 0xdd5bcfa1, 0xe9e2697e, 0x29dfa729, 0x21e34af7, 0x523e33c5,
    0xc1f70c0c, 0xe0769dfc, 0xe3ca89fd, 0xf3aca081, 0x9f4bd79b, 0x5c120288, 0x4375bd8c, 0x30b494b7,
    0x769aef37, 0x9c514128, 0xef0a25ad, 0x8e21f680, 0xc5a30ff8, 0xc1d281f6, 0x636449c7, 0xadd803a4,
    0xad8cc388, 0x1021fcc6, 0x81c1cc97, 0x6c6ad10e, 0xc30b101e, 0x7fcd6ab5, 0xdf6aeebc, 0xe9c9f904,
    0xc90a8fb5, 0xf2fb2196, 0xa6d8197a, 0xef8a2daa, 0x2303129c, 0xb01ac005, 0x6faa7a42, 0xf83b437b,
    0xcd0c455c, 0x1080b2e3, 0xa43d8978, 0x72a9df6c, 0xc4be56b2, 0x090ddf06, 0xad651804, 0x081246cc,
    0x5081ad85, 0x496e95c8, 0x94245264, 0xeca781a7, 0x9dab76a8, 0xef0a25ad, 0xd804f9b7, 0xbecbeed7,
    0xec64dd82, 0xff60a462, 0x0baf1dad, 0xd80593ee, 0x1db6ac59, 0x3eebeb2b, 0x08ab152b, 0xef0a25ad,
    0x52b865cc, 0x52e9f967, 0xd3e38013, 0x91fd4378, 0xef0a25ad, 0x12465f2d, 0xe477f6f2, 0xc5609349,
];
