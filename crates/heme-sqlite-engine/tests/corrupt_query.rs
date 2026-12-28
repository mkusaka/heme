//! Queries on damaged databases.
//!
//! Each case damages a small database in a repeatable way and runs one query. No case may
//! panic, hang or allocate without bound, and the result, which is the output or the error,
//! must be the one Blood's `bsqlite` gave. `GOLDEN` holds a hash of each of those results.
//! Statements prepared once and run again on such a database must repeat their answer, and
//! the largest limits, frames and results must end as they do in Blood.
//!
//! `CORRUPT_CASES` and `CORRUPT_SEED` run that many other cases instead. With `BSQLITE` set
//! to Blood's program they are compared with it, and `CORRUPT_PRINT=1` prints its results in
//! the form of `GOLDEN`. Without it they only have to stay within the limits.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use heme_sqlite_engine::{
    Database, OwnedVal, ResidentStep, Statement, StepResult, error_text, execute_script,
    resident_range_sum,
};

/// No query on a damaged database needs more than this much memory at once.
const MAX_HEAP: usize = 256 << 20;
/// A query that keeps as many rows as it may, while its largest array grows.
const MAX_HEAP_KEPT: usize = 512 << 20;
/// Nor this long, even on a busy machine and without optimization.
const MAX_TIME: Duration = Duration::from_secs(60);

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

    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let now = LIVE.fetch_add(size, Ordering::Relaxed) + size - l.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        // SAFETY: the caller's guarantees are passed on.
        unsafe { System.realloc(p, l, size) }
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
        let dir = std::env::temp_dir().join(format!("corrupt-query-{}-{name}", std::process::id()));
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

fn digest(r: &Outcome) -> u32 {
    let (b, sign) = match r {
        Ok(out) => (&out[..], 0),
        Err(e) => (e.as_bytes(), u64::MAX),
    };
    let h = b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, c| {
        (h ^ u64::from(*c)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    ((h ^ h >> 32) ^ sign) as u32
}

const PAGE: usize = 512;

/// Tables with every kind of index, with enough rows for interior pages, long values on
/// overflow pages and equal keys.
fn fixture_script() -> String {
    let mut s = String::from(
        "PRAGMA page_size=512;
        CREATE TABLE t(a INTEGER PRIMARY KEY, b TEXT, c REAL, d INTEGER, e BLOB);
        CREATE TABLE u(id INTEGER PRIMARY KEY, ta INTEGER, name TEXT COLLATE NOCASE, v NUMERIC);
        CREATE TABLE w(k TEXT, n INTEGER, z, PRIMARY KEY(k, n)) WITHOUT ROWID;
        CREATE TABLE g(p INTEGER, q INTEGER, r TEXT);
        CREATE TABLE one(x);
        INSERT INTO one VALUES(1);
        BEGIN;\n",
    );
    let mut r = Rng(7);
    let text = |r: &mut Rng, i: usize| match r.below(6) {
        0 => "'ab'".to_string(),
        1 => "'cd'".to_string(),
        2 => "''".to_string(),
        3 => format!("'k{i}'"),
        4 => format!("'{}'", "w".repeat(1 + r.below(90))),
        _ => "'Zz'".to_string(),
    };
    for i in 1..=90 {
        let b = text(&mut r, i);
        let quarter = format!("{}.25", i / 4);
        let c = r.pick(&["NULL", &quarter, "-1.5", "1e300"]).to_string();
        let ds = [
            (i % 7).to_string(),
            format!("-{i}"),
            (1u64 << 40).to_string(),
        ];
        let d = r.pick(&["NULL", &ds[0], &ds[1], &ds[2]]).to_string();
        let e = if i % 11 == 0 {
            format!("x'{}'", "79".repeat(PAGE + 200))
        } else {
            format!("x'{}'", "a5".repeat(r.below(12)))
        };
        s += &format!(
            "INSERT INTO t VALUES({}, {b}, {c}, {d}, {e});\n",
            i * 3 - r.below(3)
        );
        let (ta, name) = (1 + r.below(270), r.pick(&["Ann", "ann", "bob", "Cy"]));
        let v = r.pick(&["1", "2.5", "'7'", "'q'", "NULL"]);
        s += &format!("INSERT INTO u VALUES({i}, {ta}, '{name}', {v});\n");
        let k = r.pick(&["a", "bb", "ccc", "dddd", "e"]);
        s += &format!("INSERT INTO w VALUES('{k}', {i}, {});\n", text(&mut r, i));
        let (q, t) = (
            r.below(45) as i64 - 5,
            r.pick(&["'x'", "'y'", "NULL", "'longer text'"]),
        );
        s += &format!("INSERT INTO g VALUES({}, {q}, {t});\n", i % 9);
    }
    s + "COMMIT;
        CREATE INDEX t_b ON t(b);
        CREATE INDEX t_dc ON t(d DESC, c);
        CREATE INDEX u_ta ON u(ta);
        CREATE INDEX u_nv ON u(name, v);
        CREATE INDEX g_p ON g(p, q);
        CREATE INDEX t_part ON t(c) WHERE d IS NOT NULL;
        CREATE INDEX w_z ON w(z);"
}

const QUERIES: &[&str] = &[
    // Scans, seeks and ranges.
    "SELECT * FROM t",
    "SELECT a, length(e) FROM t WHERE a BETWEEN 40 AND 200",
    "SELECT a, d FROM t WHERE a IN (3, 57, 99, 200, -1)",
    "SELECT a, b, c FROM t WHERE b > 'c' ORDER BY b LIMIT 7",
    "SELECT a, d, c FROM t WHERE d > 2 ORDER BY d DESC LIMIT 20",
    "SELECT a, b FROM t WHERE a = 3 OR b = 'Zz' OR d = 5",
    "SELECT c FROM t WHERE c > 10 AND d IS NOT NULL ORDER BY c LIMIT 9",
    "SELECT * FROM w WHERE k = 'ccc' AND n > 10",
    "SELECT n FROM w WHERE z = 'ab'",
    "SELECT * FROM g ORDER BY rowid DESC LIMIT 5",
    // Joins.
    "SELECT t.a, u.name FROM t JOIN u ON u.ta = t.a",
    "SELECT t.a, u.id, u.v FROM u JOIN t ON t.a = u.ta WHERE u.name = 'ann'",
    "SELECT count(*) FROM t JOIN u ON t.a = u.ta JOIN g ON g.p = t.d",
    "SELECT t.a, u.id FROM t LEFT JOIN u ON u.ta = t.a WHERE t.a < 60",
    "SELECT g1.q, g2.q FROM g g1 JOIN g g2 ON g1.p = g2.p AND g1.q = g2.q + 1",
    "SELECT x.r, y.k FROM g x JOIN w y ON x.q = y.n",
    "SELECT u.name, t.b FROM u, t WHERE u.v = t.d",
    "SELECT t.a, u.id, g.q FROM t LEFT JOIN u ON u.ta = t.a LEFT JOIN g ON g.p = t.d LIMIT 40",
    // Aggregates and groups.
    "SELECT count(*), count(b), min(c), max(b), avg(a), total(c) FROM t",
    "SELECT count(DISTINCT b), group_concat(a) FROM t WHERE a < 90",
    "SELECT d, count(*), sum(a) FROM t GROUP BY d",
    "SELECT b, count(*) c FROM t GROUP BY b HAVING c > 1 ORDER BY c DESC, b",
    "SELECT max(a), min(a) FROM t",
    "SELECT max(b) FROM t",
    "SELECT min(d) FROM t WHERE d > 0",
    "SELECT DISTINCT d, c FROM t ORDER BY 1, 2",
    "SELECT k, count(*), max(n) FROM w GROUP BY k",
    "SELECT p, sum(q), group_concat(r) FROM g GROUP BY p",
    "SELECT name, count(*), sum(v) FROM u GROUP BY name",
    "SELECT typeof(e), count(*), sum(length(e)) FROM t GROUP BY 1",
    // Windows.
    "SELECT a, row_number() OVER (ORDER BY d, a) FROM t",
    "SELECT p, q, sum(q) OVER (PARTITION BY p ORDER BY q ROWS BETWEEN 2 PRECEDING AND 1 FOLLOWING) FROM g",
    "SELECT p, rank() OVER (PARTITION BY p ORDER BY q), dense_rank() OVER (ORDER BY q) FROM g",
    "SELECT q, lag(q, 2, -1) OVER (PARTITION BY p ORDER BY q), lead(q) OVER (ORDER BY rowid) FROM g",
    "SELECT q, sum(q) OVER (ORDER BY q RANGE BETWEEN 3 PRECEDING AND CURRENT ROW) FROM g",
    "SELECT q, count(*) OVER (ORDER BY q GROUPS BETWEEN 1 PRECEDING AND 1 FOLLOWING EXCLUDE TIES) FROM g",
    "SELECT ntile(4) OVER (ORDER BY q), nth_value(q, 3) OVER (PARTITION BY p) FROM g",
    // Subqueries and compounds.
    "SELECT a FROM t WHERE a IN (SELECT ta FROM u WHERE name = 'bob')",
    "SELECT a FROM t WHERE NOT EXISTS (SELECT 1 FROM u WHERE u.ta = t.a) AND a < 100",
    "SELECT a, (SELECT count(*) FROM u WHERE u.ta = t.a) FROM t WHERE a < 120",
    "SELECT a, (SELECT max(q) FROM g WHERE g.p = t.d) FROM t LIMIT 40",
    "SELECT (SELECT b FROM t WHERE a = u.ta) FROM u",
    "SELECT * FROM (SELECT d, count(*) n FROM t GROUP BY d) s JOIN g ON g.p = s.d WHERE n > 1 LIMIT 30",
    "WITH x AS (SELECT a, b FROM t WHERE a < 90) SELECT x.a, y.a FROM x JOIN x y ON x.b = y.b",
    "SELECT a FROM t UNION SELECT id FROM u ORDER BY 1 LIMIT 50",
    "SELECT b FROM t EXCEPT SELECT name FROM u",
    // Limits.
    "SELECT a FROM t LIMIT 5 OFFSET 80",
    "SELECT a FROM t LIMIT 9223372036854775807 OFFSET 9223372036854775807",
    "SELECT a FROM t ORDER BY c DESC, a LIMIT 10 OFFSET 20",
    "SELECT a FROM t ORDER BY c LIMIT 9223372036854775807 OFFSET 3",
];

fn put(d: &mut [u8], at: usize, b: &[u8]) {
    if let Some(to) = d.get_mut(at..at + b.len()) {
        to.copy_from_slice(b);
    }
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
    let count = usize::from(d[h + 3]) << 8 | usize::from(d[h + 4]);
    let array = h + if leaf { 8 } else { 12 };
    let valid = matches!(d[h], 2 | 5 | 10 | 13) && (1..PAGE / 2).contains(&count);
    // A pointer to a cell, and the cell.
    let cell = |r: &mut Rng, d: &[u8]| {
        let at = array + 2 * r.below(count);
        let off = usize::from(d[at]) << 8 | usize::from(d[at + 1]);
        (at, (base + off).min(d.len() - 24))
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
    match r.below(18) {
        0 | 1 => {
            let at = base + r.below(PAGE);
            d[at] ^= 1 << r.below(8);
        }
        2 => d[base + r.below(PAGE)] = any,
        3 => {
            let c = [
                0,
                1,
                count + 1,
                count + 200,
                0xffff,
                count.saturating_sub(1),
                PAGE / 2,
            ];
            put(d, h + 3, &(r.pick(&c) as u16).to_be_bytes());
        }
        4 if valid => {
            let at = cell(r, d).0;
            let off = [0, 1, PAGE - 1, PAGE - 3, PAGE, 0xffff, r.below(PAGE)];
            put(d, at, &(r.pick(&off) as u16).to_be_bytes());
        }
        5 if valid && !leaf => {
            let at = cell(r, d).1;
            put(d, at, &page(r));
        }
        6 if !leaf => put(d, h + 8, &page(r)),
        // Cells: their length, row number, record header and overflow page.
        7..=11 if valid => {
            let c = cell(r, d).1 + if leaf { 0 } else { 4 };
            let mut at = past_varint(d, c);
            let edge = r.pick(&[0, 1, 2, 9, 10, 11, 12, 13, 0x7f, 0x80, 0xff, any]);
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
                    // The length of the record header, or one of the types in it.
                    let at = if k == 4 { at } else { at + 1 + r.below(5) };
                    put(d, at, &[edge]);
                }
            }
        }
        12 => {
            let cut = [
                d.len() - PAGE,
                d.len() - 1 - r.below(PAGE),
                PAGE + r.below(d.len() - PAGE),
            ];
            d.truncate(r.pick(&cut));
        }
        13 if valid => {
            let (a, b) = (cell(r, d).0, cell(r, d).0);
            (d[a], d[a + 1], d[b], d[b + 1]) = (d[b], d[b + 1], d[a], d[a + 1]);
        }
        14 => {
            let at = base + r.below(PAGE);
            let (b, len) = (r.pick(&[0, 0xff]), 1 + r.below(60));
            put(d, at, &vec![b; len]);
        }
        15 => d[h] = r.pick(&[2, 5, 10, 13, 0, 255]),
        16 => {
            let size = [0, 1, n - 1, n + 1, 0xffff_ffff];
            put(d, 28, &(r.pick(&size) as u32).to_be_bytes());
        }
        // Another page of the file in place of this one.
        _ if p > 0 => {
            let from = PAGE * (1 + r.below(n - 1));
            d.copy_within(from..from + PAGE, base);
        }
        _ => {}
    }
}

struct Cases {
    dir: Scratch,
    whole: Vec<u8>,
    seed: u64,
}

impl Cases {
    fn new(name: &str, seed: u64) -> Cases {
        let dir = Scratch::new(name);
        let db = dir.file("whole.db");
        run(&dir, &db, &fixture_script()).expect("fixture");
        let whole = std::fs::read(&db).expect("fixture");
        Cases { dir, whole, seed }
    }

    /// Writes the database of case `i` and returns it with its query.
    fn make(&self, i: usize) -> (PathBuf, &'static str) {
        let mut r = Rng(self.seed.wrapping_mul(1 << 32).wrapping_add(i as u64));
        let mut d = self.whole.clone();
        for _ in 0..r.pick(&[1, 1, 1, 2, 3]) {
            if d.len() < 2 * PAGE {
                break;
            }
            damage(&mut d, &mut r);
        }
        let db = self.dir.file("damaged.db");
        std::fs::write(&db, d).expect("damaged database");
        (db, QUERIES[i % QUERIES.len()])
    }

    /// Runs one query within the limits on time and memory.
    fn measured(&self, sql: &str, db: &Path, heap: usize) -> Outcome {
        PEAK.store(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
        let start = Instant::now();
        let r = run(&self.dir, db, sql);
        let peak = PEAK.load(Ordering::Relaxed);
        assert!(start.elapsed() < MAX_TIME, "{sql}: {:?}", start.elapsed());
        assert!(peak < heap, "{sql}: {peak} bytes");
        r
    }

    /// Runs one case within its limits.
    fn check(&self, i: usize) -> (PathBuf, &'static str, Outcome) {
        let (db, sql) = self.make(i);
        let r = std::panic::catch_unwind(|| self.measured(sql, &db, MAX_HEAP));
        let r = r.unwrap_or_else(|_| panic!("case {i} of seed {}: {sql}", self.seed));
        (db, sql, r)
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
fn damaged_databases_answer_as_blood_does() {
    let Ok(blood) = std::env::var("BSQLITE") else {
        if std::env::var_os("CORRUPT_CASES").is_some() {
            let cases = Cases::new("limits", number("CORRUPT_SEED", 1));
            (0..number("CORRUPT_CASES", 0) as usize).for_each(|i| drop(cases.check(i)));
            return;
        }
        let cases = Cases::new("golden", 1);
        assert_eq!(
            digest(&Ok(cases.whole.clone())),
            FIXTURE,
            "the fixture has changed"
        );
        for (i, want) in GOLDEN.iter().enumerate() {
            let (_, sql, r) = cases.check(i);
            assert_eq!(digest(&r), *want, "case {i}: {sql}: {}", show(&r));
        }
        return;
    };
    let cases = Cases::new("live", number("CORRUPT_SEED", 1));
    let print = std::env::var_os("CORRUPT_PRINT").is_some();
    let n = number("CORRUPT_CASES", 1_000) as usize;
    let (mut errors, mut traps, mut wrong) = (0, 0, vec![]);
    for i in 0..n {
        let (db, sql, r) = cases.check(i);
        let want = run_blood(&blood, &db, sql);
        if print {
            println!("GOLDEN {}", digest(&want));
        }
        errors += usize::from(want.is_err());
        let trap = want.as_ref().is_err_and(|e| e.starts_with("trap"));
        traps += usize::from(trap);
        if if trap { r.is_ok() } else { r != want } {
            wrong.push(format!(
                "case {i}: {sql}\n  Blood {}\n  here  {}",
                show(&want),
                show(&r)
            ));
        }
    }
    println!(
        "{n} cases, {errors} errors in Blood, {traps} of them traps, {} differ",
        wrong.len()
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Statements with one or two row numbers as parameters.
const PREPARED: &[&str] = &[
    "SELECT sum(d) FROM t WHERE a BETWEEN ?1 AND ?2",
    "SELECT count(*) FROM t WHERE a >= ?1 AND a < ?2",
    "SELECT count(*) FROM u WHERE id > ?1",
    "SELECT sum(ta) FROM u WHERE id <= ?1",
    "SELECT a, d FROM t WHERE a > ?1 AND a <= ?2",
    "SELECT * FROM t WHERE a = ?1",
    "SELECT id, ta FROM u WHERE id BETWEEN ?1 AND ?2",
    "SELECT ta, id FROM u WHERE ta BETWEEN ?1 AND ?2 ORDER BY ta",
    "SELECT a FROM t WHERE d = ?1",
    "SELECT n, z FROM w WHERE k = 'a' AND n > ?1",
    "SELECT t.a, u.id FROM t JOIN u ON u.ta = t.a WHERE t.a > ?1",
    "SELECT d, count(*) FROM t WHERE a > ?1 GROUP BY d",
];

type Rows = Result<Vec<String>, String>;

/// Runs a statement from its first row to its last.
fn rows(db: &mut Database, st: &mut Statement, bounds: &[i64]) -> Rows {
    let r = (|| {
        st.reset(db)?;
        for i in 0..st.parameter_count() {
            st.bind(i + 1, &OwnedVal::Int(bounds[i as usize]))?;
        }
        let mut got = vec![];
        while st.step(db)? == StepResult::Row {
            for c in 0..st.column_count() {
                got.push(format!("{:?}", st.column(c)?));
            }
        }
        Ok(got)
    })();
    r.map_err(|e| error_text(e).to_string())
}

/// The sum or count from the cached pages alone, when those are enough.
fn resident(db: &mut Database, st: &Statement) -> Option<String> {
    if st.plan.range_sum.root == 0 {
        return None;
    }
    let mut v = OwnedVal::Null;
    let step = resident_range_sum(&mut db.session, st.plan.range_sum, &st.values, &mut v);
    matches!(step, ResidentStep::Row).then(|| format!("{v:?}"))
}

/// Warm caches and layouts checked before must not change an answer, even one from a
/// damaged page.
#[test]
fn repeated_statements_on_damaged_databases_agree() {
    let cases = Cases::new("prepared", number("CORRUPT_SEED", 3));
    let (mut answers, mut errors, mut cached) = (0, 0, 0);
    for i in 0..number("CORRUPT_CASES", 1_200) as usize {
        let (path, _) = cases.make(i);
        let sql = PREPARED[i % PREPARED.len()];
        let mut r = Rng(i as u64);
        let ends = [i64::MIN, i64::MAX, -1, 0, 1, 30, 91, 150, 270, i64::MAX - 1];
        let (a, b) = (r.pick(&ends), r.pick(&ends));
        let bounds = if r.below(4) == 0 {
            [a, b]
        } else {
            [a.min(b), a.max(b)]
        };
        let Ok(mut db) = Database::open(text(&path)) else {
            continue;
        };
        let Ok(mut st) = db.prepare(sql) else {
            continue;
        };
        let first = rows(&mut db, &mut st, &bounds);
        let Ok(want) = &first else {
            errors += 1;
            // The connection must stay usable, whatever it answers now.
            let _ = rows(&mut db, &mut st, &bounds);
            let _ = resident(&mut db, &st);
            continue;
        };
        answers += 1;
        for _ in 0..2 {
            let again = rows(&mut db, &mut st, &bounds);
            assert_eq!(again.as_ref(), Ok(want), "case {i}: {sql} {bounds:?}");
            if let Some(v) = resident(&mut db, &st) {
                cached += 1;
                assert_eq!(vec![v], *want, "case {i}: {sql} {bounds:?} from the cache");
            }
        }
    }
    println!("{answers} answers, {errors} errors, {cached} from cached pages");
    assert!(answers > 0 && errors > 0 && cached > 0);
}

/// Results on the undamaged database: the output without its line ends, or the error.
const LIMITS: &[(&str, &str)] = &[
    (
        "SELECT a FROM t LIMIT 9223372036854775807 OFFSET 88",
        "266 269",
    ),
    (
        "SELECT a FROM t WHERE a < 10 LIMIT -9223372036854775807 OFFSET -9223372036854775807",
        "2 5 9",
    ),
    (
        "SELECT a FROM t ORDER BY c, a LIMIT 2 OFFSET 9223372036854775807",
        "",
    ),
    (
        "SELECT a FROM t UNION SELECT id FROM u ORDER BY 1 DESC LIMIT 9223372036854775807 OFFSET 140",
        "10 9 8 7 6 5 4 3 2 1",
    ),
    (
        "SELECT count(*) FROM (SELECT * FROM t, u LIMIT 9223372036854775807 OFFSET 8000)",
        "100",
    ),
    (
        "SELECT sum(q) OVER (ORDER BY rowid ROWS BETWEEN 9223372036854775807 PRECEDING AND 9223372036854775807 FOLLOWING) FROM g LIMIT 1",
        "1674",
    ),
    (
        "SELECT count(*) OVER (ORDER BY q RANGE BETWEEN 9223372036854775807 PRECEDING AND 9223372036854775807 FOLLOWING) FROM g LIMIT 1",
        "90",
    ),
    (
        "SELECT lag(q, 9223372036854775807, 'none') OVER (ORDER BY q), ntile(9223372036854775807) OVER (ORDER BY q) FROM g LIMIT 1",
        "none\t1",
    ),
    // Too much to keep, in each of the places that keep rows.
    (
        "SELECT x.q FROM g x, g y, g z ORDER BY y.q || hex(zeroblob(200)), z.q",
        "error: query exceeds resource limit",
    ),
    (
        "SELECT count(*) FROM (SELECT DISTINCT x.rowid, y.rowid, z.rowid FROM g x, g y, g z)",
        "error: query exceeds resource limit",
    ),
    (
        "SELECT x.rowid, y.rowid, z.rowid, count(*) FROM g x, g y, g z GROUP BY 1, 2, 3",
        "error: query exceeds resource limit",
    ),
    (
        "SELECT length(group_concat(x.b || hex(y.e))) FROM t x, t y, t z",
        "error: query exceeds resource limit",
    ),
    (
        "SELECT row_number() OVER (ORDER BY z.q) FROM g x, g y, g z",
        "error: query exceeds resource limit",
    ),
    (
        "SELECT x.a || hex(zeroblob(200)) FROM t x, t y, t z UNION ALL SELECT 1 ORDER BY 1",
        "error: query exceeds resource limit",
    ),
];

#[test]
fn largest_limits_and_results_end_as_in_blood() {
    let cases = Cases::new("largest", 0);
    let db = cases.dir.file("whole.db");
    let blood = std::env::var("BSQLITE").ok();
    let mut wrong = vec![];
    for (sql, want) in LIMITS {
        let r = cases.measured(sql, &db, MAX_HEAP_KEPT);
        if let Some(blood) = &blood {
            assert_eq!(r, run_blood(blood, &db, sql), "{sql}");
        }
        let got = match &r {
            Ok(out) => String::from_utf8_lossy(out).trim_end().replace('\n', " "),
            Err(e) => format!("error: {e}"),
        };
        if got != *want {
            wrong.push(format!("{sql}\n  {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The hash of the undamaged database. When the writer lays out pages in another way, the
/// cases change with it and `GOLDEN` has to be made again.
const FIXTURE: u32 = 1_567_524_113;

#[rustfmt::skip]
const GOLDEN: &[u32] = &[
    1945603879 , 370061319 , 2419441810 , 3201353813 , 4257383534 , 3084395346 , 434354128 ,
    1677614035 , 4257383534 , 3490649532 , 439138405 , 4257383534 , 709643387 , 4148531036 ,
    395139282 , 1428616566 , 4088092315 , 4257383534 , 4257383534 , 3401658689 , 1735150710 ,
    2756159825 , 4257383534 , 3706576513 , 3857038237 , 4257383534 , 3433924649 , 3857038237 ,
    132990825 , 4257383534 , 1410195915 , 1478009541 , 570714163 , 1713744897 , 4099710137 ,
    4257383534 , 3921336639 , 1382945357 , 2019712885 , 4267286776 , 681040992 , 718592081 ,
    3857038237 , 1597956163 , 4257383534 , 3857038237 , 913001253 , 1339080641 , 2307692209 ,
    3857038237 , 1608462839 , 3857038237 , 2419441810 , 3201353813 , 3857038237 , 4257383534 ,
    434354128 , 1677614035 , 1637503054 , 3490649532 , 4257383534 , 3546432281 , 709643387 ,
    3857038237 , 395139282 , 1428616566 , 4088092315 , 4257383534 , 1540224646 , 3401658689 ,
    1735150710 , 4257383534 , 4257383534 , 3857038237 , 4257383534 , 2932329482 , 3433924649 ,
    4257383534 , 132990825 , 2066677404 , 3857038237 , 1478009541 , 3857038237 , 1713744897 ,
    4099710137 , 2191179480 , 3921336639 , 1382945357 , 2019712885 , 4267286776 , 681040992 ,
    3857038237 , 4257383534 , 1597956163 , 2662230493 , 916978051 , 3857038237 , 4257383534 ,
    2307692209 , 2278546787 , 3857038237 , 370061319 , 2419441810 , 3201353813 , 1686501144 ,
    3857038237 , 434354128 , 1677614035 , 4257383534 , 3490649532 , 4257383534 , 3546432281 ,
    709643387 , 4148531036 , 395139282 , 1428616566 , 4257383534 , 4257383534 , 4179161920 ,
    3401658689 , 2270783027 , 2756159825 , 3549371915 , 3706576513 , 3007507461 , 2932329482 ,
    3433924649 , 1961843869 , 132990825 , 4257383534 , 4257383534 , 3857038237 , 570714163 ,
    1713744897 , 4099710137 , 2191179480 , 3921336639 , 4257383534 , 2019712885 , 4257383534 ,
    4257383534 , 718592081 , 2354002981 , 1597956163 , 3857038237 , 916978051 , 4257383534 ,
    1339080641 , 2307692209 , 2278546787 , 4257383534 , 370061319 , 2419441810 , 3201353813 ,
    1686501144 , 3084395346 , 434354128 , 1677614035 , 1637503054 , 3490649532 , 439138405 ,
    3546432281 , 649994726 , 4148531036 , 395139282 , 3857038237 , 4088092315 , 3351205431 ,
    1820422391 , 3401658689 , 1735150710 , 2756159825 , 3549371915 , 3857038237 , 3007507461 ,
    2932329482 , 3433924649 , 1961843869 , 132990825 , 3857038237 , 1410195915 , 1478009541 ,
    570714163 , 4257383534 , 4099710137 , 2191179480 , 3921336639 , 4257383534 , 2019712885 ,
    4267286776 , 681040992 , 718592081 , 2354002981 , 1597956163 , 3857038237 , 4257383534 ,
    913001253 , 4257383534 , 4257383534 , 2278546787 , 1945603879 , 370061319 , 2419441810 ,
    3201353813 , 1686501144 , 4257383534 , 4257383534 , 1677614035 , 1637503054 , 3857038237 ,
    439138405 , 4257383534 , 709643387 , 4148531036 , 395139282 , 4257383534 , 4088092315 ,
    3351205431 , 4179161920 , 3401658689 , 1735150710 , 2756159825 , 3857038237 , 3706576513 ,
    3007507461 , 2932329482 , 3144891502 , 4257383534 , 132990825 , 2066677404 , 1410195915 ,
    1478009541 , 570714163 , 1713744897 , 4099710137 , 2191179480 , 3921336639 , 3857038237 ,
    2019712885 , 4267286776 , 3857038237 , 718592081 , 3857038237 , 4257383534 , 3857038237 ,
    4257383534 , 913001253 , 1339080641 , 2307692209 , 2278546787 , 4257383534 , 370061319 ,
    2419441810 , 3201353813 , 1686501144 , 3084395346 , 434354128 , 1677614035 , 1637503054 ,
    3490649532 , 439138405 , 3857038237 , 709643387 , 4148531036 , 395139282 , 4257383534 ,
    4257383534 , 3351205431 , 4257383534 , 3401658689 , 3857038237 , 2756159825 , 3857038237 ,
    3857038237 , 4257383534 , 2932329482 , 3433924649 , 1961843869 , 3857038237 , 4257383534 ,
    4257383534 , 1478009541 , 570714163 , 1713744897 , 4099710137 , 2191179480 , 4257383534 ,
    1382945357 , 2019712885 , 4267286776 , 681040992 , 718592081 , 2354002981 , 1597956163 ,
    4257383534 , 4257383534 , 913001253 , 4257383534 , 2307692209 , 2278546787 , 1945603879 ,
    370061319 , 2419441810 , 3201353813 , 1686501144 , 4257383534 , 434354128 , 1677614035 ,
    1637503054 , 3490649532 , 439138405 , 4257383534 , 4257383534 , 4257383534 , 395139282 ,
    1428616566 , 4088092315 , 3351205431 , 4257383534 , 3401658689 , 1735150710 , 2756159825 ,
    3549371915 , 3857038237 , 3007507461 , 4257383534 , 3433924649 , 4257383534 , 3857038237 ,
    2066677404 , 1410195915 , 1478009541 , 3857038237 , 3857038237 , 4099710137 , 2191179480 ,
    3921336639 , 3857038237 , 4257383534 , 4267286776 , 681040992 , 4257383534 , 4257383534 ,
    1597956163 , 2662230493 , 916978051 , 913001253 , 1339080641 , 4257383534 , 2278546787 ,
    1945603879 , 370061319 , 2419441810 , 3201353813 , 1686501144 , 3084395346 , 434354128 ,
    1677614035 , 1637503054 , 3857038237 , 3857038237 , 3546432281 , 4257383534 , 4148531036 ,
    395139282 , 1428616566 , 4088092315 , 3351205431 , 4179161920 , 3401658689 , 1735150710 ,
    2756159825 , 3549371915 , 3857038237 , 3007507461 , 2932329482 , 3433924649 , 2539274486 ,
    3857038237 , 2066677404 , 4257383534 , 1478009541 , 3857038237 , 1713744897 , 4099710137 ,
    2191179480 , 3921336639 , 3857038237 , 2019712885 , 4267286776 , 681040992 , 718592081 ,
    2354002981 , 1597956163 , 3857038237 , 916978051 , 913001253 , 1339080641 , 2307692209 ,
    2278546787 , 1945603879 , 4257383534 , 2419441810 , 3201353813 , 1686501144 , 3084395346 ,
    4257383534 , 1677614035 , 1637503054 , 3490649532 , 4257383534 , 4257383534 , 709643387 ,
    4257383534 , 395139282 , 3719752894 , 4088092315 , 4257383534 , 4257383534 , 4257383534 ,
    1735150710 , 2756159825 , 3549371915 , 3706576513 , 4257383534 , 2932329482 , 3433924649 ,
    1961843869 , 132990825 , 2066677404 , 1410195915 , 1478009541 , 570714163 , 3857038237 ,
    4099710137 , 2191179480 , 3921336639 , 4257383534 , 2019712885 , 4267286776 , 681040992 ,
    718592081 , 4257383534 , 4257383534 , 2662230493 , 916978051 , 913001253 , 1339080641 ,
    4257383534 , 2278546787 , 1945603879 , 370061319 , 2419441810 , 3857038237 , 3857038237 ,
    3857038237 , 434354128 , 1677614035 , 4257383534 , 3490649532 , 3857038237 , 3857038237 ,
    709643387 , 4148531036 , 395139282 , 1428616566 , 4088092315 , 3351205431 , 4179161920 ,
    3401658689 , 1683699857 , 2756159825 , 3549371915 , 3706576513 , 4257383534 , 3857038237 ,
    3433924649 , 3857038237 , 132990825 , 2066677404 , 1410195915 , 1478009541 , 4257383534 ,
    1713744897 , 4099710137 , 2191179480 , 3921336639 , 1382945357 , 2019712885 , 4267286776 ,
    681040992 , 4257383534 , 3857038237 , 1597956163 , 2662230493 , 4257383534 , 913001253 ,
    1339080641 , 2307692209 , 2278546787 , 1945603879 , 370061319 , 2419441810 , 3201353813 ,
    4257383534 , 3084395346 , 434354128 , 1677614035 , 3857038237 , 3490649532 , 439138405 ,
    3857038237 , 709643387 , 4148531036 , 3857038237 , 1428616566 , 4257383534 , 3351205431 ,
    4179161920 , 3401658689 , 1735150710 , 2756159825 , 3549371915 , 3706576513 , 3007507461 ,
    2932329482 , 3433924649 , 1961843869 , 132990825 , 2066677404 , 4257383534 , 1478009541 ,
    570714163 , 1713744897 , 4099710137 , 2191179480 , 3921336639 , 3857038237 , 2019712885 ,
    3857038237 , 681040992 , 718592081 , 4257383534 , 1597956163 , 4257383534 , 4257383534 ,
    913001253 , 3857038237 , 2307692209 , 4257383534 , 4257383534 , 370061319 , 2419441810 ,
    3201353813 , 4257383534 , 3084395346 , 4257383534 , 1677614035 , 1637503054 , 3857038237 ,
    439138405 , 3546432281 , 709643387 , 4148531036 , 395139282 , 1428616566 , 4088092315 ,
    3351205431 , 4179161920 , 3401658689 , 4257383534 , 2756159825 , 4257383534 , 3706576513 ,
    3007507461 , 4257383534 , 4257383534 , 1961843869 , 132990825 , 3857038237 , 1410195915 ,
    3857038237 , 570714163 , 1713744897 , 4099710137 , 4257383534 , 3857038237 , 1382945357 ,
    2019712885 , 4267286776 , 681040992 , 4257383534 , 2354002981 , 1597956163 , 2662230493 ,
    916978051 , 913001253 , 1339080641 , 4257383534 , 3857038237 , 4257383534 , 370061319 ,
    2419441810 , 3201353813 , 1686501144 , 3084395346 , 434354128 , 1677614035 , 1637503054 ,
    3490649532 , 4257383534 , 4257383534 , 4257383534 , 4148531036 , 395139282 , 3857038237 ,
    4088092315 , 3351205431 , 3857038237 , 3857038237 , 1735150710 , 2756159825 , 3549371915 ,
    3706576513 , 4257383534 , 2932329482 , 3433924649 , 1961843869 , 132990825 , 2066677404 ,
    1410195915 , 1478009541 , 4257383534 , 1713744897 , 4099710137 , 2191179480 , 3921336639 ,
    1382945357 , 2019712885 , 4267286776 , 681040992 , 718592081 , 4257383534 , 4257383534 ,
    2662230493 , 916978051 , 913001253 , 4257383534 , 2307692209 , 4257383534 , 3632992170 ,
    370061319 , 3857038237 , 3201353813 , 1686501144 , 3857038237 , 434354128 , 1677614035 ,
    1637503054 , 3490649532 , 3857038237 , 4257383534 , 4257383534 , 4148531036 , 395139282 ,
    1428616566 , 4088092315 , 3351205431 , 4179161920 , 3857038237 , 1735150710 , 3857038237 ,
    3549371915 , 3857038237 , 3857038237 , 2932329482 , 3433924649 , 1961843869 , 132990825 ,
    2066677404 , 1410195915 , 2821643390 , 570714163 , 1713744897 , 4099710137 , 2191179480 ,
    3921336639 , 1382945357 , 2019712885 , 4257383534 , 4257383534 , 3179404170 , 3857038237 ,
    1597956163 , 4257383534 , 916978051 , 4257383534 , 1339080641 , 2307692209 , 4257383534 ,
    2425610648 , 370061319 , 3857038237 , 4257383534 , 1686501144 , 3857038237 , 434354128 ,
    1677614035 , 1637503054 , 3490649532 , 4257383534 , 3546432281 , 709643387 , 4148531036 ,
    3857038237 , 1428616566 , 4088092315 , 3351205431 , 3857038237 , 3857038237 , 4257383534 ,
    2756159825 , 3549371915 , 3706576513 , 3007507461 , 3857038237 , 3433924649 , 3857038237 ,
    132990825 , 2066677404 , 1410195915 , 1478009541 , 570714163 , 1713744897 , 4099710137 ,
    3857038237 , 3921336639 , 4257383534 , 2019712885 , 4267286776 , 681040992 , 4257383534 ,
    3857038237 , 3857038237 , 2662230493 , 3857038237 , 913001253 , 3857038237 , 2307692209 ,
    2278546787 , 1945603879 , 370061319 , 2419441810 , 3857038237 , 1686501144 , 3084395346 ,
    4257383534 , 1677614035 , 1637503054 , 3490649532 , 4257383534 , 4257383534 , 4257383534 ,
    4148531036 , 395139282 , 1428616566 , 4088092315 , 3351205431 , 3857038237 , 3857038237 ,
    4257383534 , 2756159825 , 3857038237 , 3706576513 , 3007507461 , 2932329482 , 3433924649 ,
    4257383534 , 132990825 , 2066677404 , 1410195915 , 1478009541 , 570714163 , 1713744897 ,
    3857038237 , 3857038237 , 3921336639 , 3857038237 , 2019712885 , 4267286776 , 4257383534 ,
    718592081 , 4257383534 , 4257383534 , 2662230493 , 916978051 , 913001253 , 1339080641 ,
    2307692209 , 4257383534 , 3857038237 , 370061319 , 2419441810 , 3201353813 , 1686501144 ,
    3084395346 , 434354128 , 4257383534 , 1637503054 , 3490649532 , 439138405 , 3546432281 ,
    4257383534 , 4257383534 , 395139282 , 4257383534 , 3857038237 , 4257383534 , 4179161920 ,
    3401658689 , 1735150710 , 3857038237 , 3549371915 , 3706576513 , 3007507461 , 4257383534 ,
    3433924649 , 4257383534 , 132990825 , 2066677404 , 1410195915 , 1478009541 , 570714163 ,
    4257383534 , 3857038237 , 2171301648 , 3921336639 , 1382945357 , 2019712885 , 4257383534 ,
    681040992 , 3857038237 , 2354002981 , 4257383534 , 4257383534 , 916978051 , 913001253 ,
    1339080641 , 2307692209 , 4257383534 , 2730165993 , 3857038237 , 3857038237 , 3201353813 ,
    1686501144 , 4257383534 , 434354128 , 1677614035 , 1637503054 , 3490649532 , 3857038237 ,
    3546432281 , 4257383534 , 3857038237 , 395139282 , 1428616566 , 4088092315 , 3351205431 ,
    4257383534 , 3401658689 , 1735150710 , 2756159825 , 3549371915 , 3706576513 , 3007507461 ,
    2932329482 , 4257383534 , 1961843869 , 132990825 , 3857038237 , 3857038237 , 1478009541 ,
    570714163 , 1713744897 , 4099710137 , 2191179480 , 3921336639 , 1382945357 , 1339080641 ,
    4257383534 , 681040992 , 718592081 , 4257383534 , 1597956163 , 2662230493 , 916978051 ,
    4257383534 , 1339080641 , 3857038237 , 3857038237 , 3857038237 , 370061319 , 2419441810 ,
    3201353813 , 1686501144 , 4257383534 , 4257383534 , 1677614035 , 1637503054 , 3490649532 ,
    439138405 , 3546432281 , 709643387 , 4148531036 , 395139282 , 1428616566 , 4088092315 ,
    3351205431 , 4179161920 , 3401658689 , 1735150710 , 4257383534 , 4257383534 , 4257383534 ,
    3007507461 , 2932329482 , 3433924649 , 1961843869 , 132990825 , 2066677404 , 3857038237 ,
    1478009541 , 570714163 , 3857038237 , 4099710137 , 2191179480 , 3921336639 , 1382945357 ,
    3857038237 , 4267286776 , 4257383534 , 718592081 , 2354002981 , 1597956163 , 3857038237 ,
    3857038237 , 913001253 , 1339080641 , 2307692209 , 2278546787 , 1945603879 , 370061319 ,
    2419441810 , 3857038237 , 3857038237 , 3084395346 , 434354128 , 3857038237 , 3857038237 ,
    3857038237 , 3857038237 , 3857038237 , 4257383534 , 4257383534 , 395139282 , 3857038237 ,
    4088092315 , 3351205431 , 4179161920 , 4257383534 , 1735150710 , 2756159825 , 3549371915 ,
    3706576513 , 3007507461 , 3857038237 , 3433924649 , 3857038237 , 3857038237 , 2066677404 ,
    1410195915 , 4257383534 , 570714163 , 4257383534 , 4099710137 , 2191179480 , 3857038237 ,
    1382945357 , 2019712885 , 4267286776 , 3857038237 , 718592081 , 4257383534 , 1597956163 ,
    2662230493 , 916978051 , 3857038237 , 1339080641 , 2307692209 , 2278546787 ,
];
