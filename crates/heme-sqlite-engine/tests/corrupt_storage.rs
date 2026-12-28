//! Damaged pages, B-trees, freelists, write-ahead logs and rollback journals.
//!
//! Every case names one contradiction in the file format, such as a page that is its own
//! child or a count that the file cannot hold, and runs scripts on the result. No case may
//! panic, hang or allocate without bound. The status, the output and the bytes of the files
//! afterwards must be those of Blood's `bsqlite`, which `NAMED` and `SWEEP` record.
//!
//! With `BSQLITE` set to Blood's program, the cases run through both programs instead and
//! are compared directly. `CORRUPT_PRINT=1` then prints the tables from Blood's results, and
//! `CORRUPT_CASES` and `CORRUPT_SEED` choose the cases of the sweep.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use heme_sqlite_engine::{error_text, execute_script};

/// The databases here are smaller than 1 MiB, so no request needs to be larger than this.
const MAX_REQUEST: usize = 64 << 20;
/// A case takes milliseconds. Longer than this is a loop, even on a busy machine.
const MAX_TIME: Duration = Duration::from_secs(60);

struct Measured;

static LARGEST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed to the system allocator unchanged.
unsafe impl GlobalAlloc for Measured {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LARGEST.fetch_max(l.size(), Ordering::Relaxed);
        // SAFETY: the caller's guarantees are passed on.
        unsafe { System.alloc(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: the caller's guarantees are passed on.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static HEAP: Measured = Measured;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        // The real path: sidecar files are not looked for through a symbolic link.
        let base = std::env::temp_dir()
            .canonicalize()
            .expect("temporary directory");
        let dir = base.join(format!("corrupt-storage-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch directory");
        Scratch(dir)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().expect("UTF-8 path").to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Default, PartialEq)]
struct Files {
    db: Vec<u8>,
    wal: Option<Vec<u8>>,
    journal: Option<Vec<u8>>,
}

impl Files {
    fn read(db: &str) -> Files {
        Files {
            db: std::fs::read(db).unwrap_or_default(),
            wal: std::fs::read(format!("{db}-wal")).ok(),
            journal: std::fs::read(format!("{db}-journal")).ok(),
        }
    }

    fn write(&self, db: &str) {
        std::fs::write(db, &self.db).expect("database");
        for (suffix, bytes) in [
            ("wal", &self.wal),
            ("journal", &self.journal),
            ("shm", &None),
        ] {
            let p = format!("{db}-{suffix}");
            match bytes {
                Some(b) => std::fs::write(p, b).expect("sidecar"),
                None => drop(std::fs::remove_file(p)),
            }
        }
    }
}

/// "ok" or the text of the error, and the output before it.
type Outcome = (String, Vec<u8>);

fn run(db: &str, out: &str, sql: &str) -> Outcome {
    let f = File::create(out).expect("output file");
    let status = match execute_script(db, sql, false, f.as_raw_fd()) {
        Ok(_) => "ok".to_string(),
        Err(e) => error_text(e).to_string(),
    };
    (status, std::fs::read(out).expect("output file"))
}

fn run_blood(program: &str, db: &str, sql: &str) -> Outcome {
    let r = Command::new(program)
        .args([db, sql])
        .output()
        .expect("bsqlite");
    let err = String::from_utf8_lossy(&r.stderr);
    let status = match r.status.code() {
        Some(0) => "ok".to_string(),
        Some(1) => err.trim().trim_start_matches("bsqlite: ").to_string(),
        _ => format!("trap: {}", err.trim()),
    };
    (status, r.stdout)
}

/// FNV-1a over the output and what is left on disk.
fn digest(r: &Outcome, files: &Files) -> u32 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let sides = [
        u8::from(files.wal.is_some()),
        u8::from(files.journal.is_some()),
    ];
    for part in [r.0.as_bytes(), &r.1, &files.db, &sides] {
        for b in part
            .iter()
            .copied()
            .chain((part.len() as u64).to_le_bytes())
        {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    (h ^ h >> 32) as u32
}

/// Runs one case on a thread of its own, so that an endless loop fails by its name.
fn limited(dir: &Scratch, name: &str, before: &Files, sql: &str) -> (Outcome, Files) {
    let (db, out) = (dir.path("damaged.db"), dir.path("out"));
    before.write(&db);
    LARGEST.store(0, Ordering::Relaxed);
    let (done, wait) = mpsc::channel();
    let (path, script) = (db.clone(), sql.to_string());
    let worker = std::thread::spawn(move || {
        let r = run(&path, &out, &script);
        let _ = done.send(());
        r
    });
    if wait.recv_timeout(MAX_TIME) == Err(mpsc::RecvTimeoutError::Timeout) {
        panic!("{name}: no result after {MAX_TIME:?}");
    }
    let r = worker.join().unwrap_or_else(|_| panic!("{name}: panicked"));
    let largest = LARGEST.load(Ordering::Relaxed);
    assert!(
        largest < MAX_REQUEST,
        "{name}: a request for {largest} bytes"
    );
    (r, Files::read(&db))
}

fn be16(d: &[u8], at: usize) -> usize {
    usize::from(d[at]) << 8 | usize::from(d[at + 1])
}

fn be32(d: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

fn put(d: &mut [u8], at: usize, b: &[u8]) {
    d[at..at + b.len()].copy_from_slice(b);
}

fn put16(d: &mut [u8], at: usize, v: usize) {
    put(d, at, &(v as u16).to_be_bytes());
}

fn put32(d: &mut [u8], at: usize, v: u32) {
    put(d, at, &v.to_be_bytes());
}

/// The byte after the varint at `at`.
fn past_varint(d: &[u8], at: usize) -> usize {
    at + 1 + d[at..].iter().take(8).take_while(|b| **b >= 0x80).count()
}

const PS: usize = 512;

const FIXTURE: &str = "
    CREATE TABLE t(a INTEGER PRIMARY KEY, b TEXT, c INT, d BLOB);
    CREATE TABLE w(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID;
    CREATE TABLE gone(x);
    CREATE INDEX t_cb ON t(c, b);
    CREATE INDEX t_ca ON t(c, a);";

/// Interior and leaf pages of each kind, overflow chains, free blocks and, for pages of 512
/// bytes, a freelist: three times `spare` bytes were stored and deleted.
fn fixture(dir: &Scratch, page_size: usize, spare: usize) -> Vec<u8> {
    let mut s = format!("PRAGMA page_size={page_size};{FIXTURE} BEGIN;");
    for i in 1..=90 {
        let long = if i % 9 == 0 {
            700 * (i / 9 % 4 + 1)
        } else {
            i % 5 * 9
        };
        s += &format!(
            "INSERT INTO t VALUES({}, 'b{i}', {}, zeroblob({long}));",
            i * 2,
            i * 7 % 31
        );
        s += &format!(
            "INSERT INTO w VALUES('key{i:03}{}', {i});",
            "z".repeat(i % 4 * 11)
        );
    }
    for _ in 0..3 {
        s += &format!("INSERT INTO gone VALUES(zeroblob({spare}));");
    }
    s += "COMMIT; DELETE FROM t WHERE a % 22 = 0; DELETE FROM w WHERE v % 11 = 0; DROP TABLE gone;";
    let db = dir.path("fixture.db");
    let r = run(&db, &dir.path("out"), &s);
    assert_eq!(r.0, "ok", "fixture");
    let d = std::fs::read(&db).expect("fixture");
    std::fs::remove_file(db).expect("fixture");
    d
}

/// Where the parts of the fixture are. Pages are numbered from 1.
struct Parts {
    pages: u32,
    trunk: u32,
    /// The root of the table, an interior page, and its first two children.
    root: u32,
    children: [u32; 2],
    index_root: u32,
    index_leaf: u32,
    /// A leaf of the index that holds only integers.
    number_leaf: u32,
    /// A leaf of the table that holds a cell with an overflow page, that cell and that page.
    spilled: u32,
    spilled_cell: usize,
    overflow: u32,
}

fn at(page: u32) -> usize {
    (page as usize - 1) * PS
}

fn cell(d: &[u8], page: u32, slot: usize) -> usize {
    let h = at(page);
    let array = h + if matches!(d[h], 2 | 5) { 12 } else { 8 };
    h + be16(d, array + 2 * slot)
}

/// Where a record at `c` has the number of its first overflow page, for a page of `kind`.
fn first_overflow(d: &[u8], kind: u8, c: usize) -> Option<usize> {
    if kind == 5 || d[c] < 0x80 {
        return None;
    }
    let total = usize::from(d[c] & 0x7f) << 7 | usize::from(d[c + 1]);
    // The size of the local part of a record, from the file format.
    let max = if kind == 13 {
        PS - 35
    } else {
        (PS - 12) * 64 / 255 - 23
    };
    let min = (PS - 12) * 32 / 255 - 23;
    if total <= max {
        return None;
    }
    let k = min + (total - min) % (PS - 4);
    let local = if k <= max { k } else { min };
    let body = past_varint(d, c);
    let body = if kind == 13 {
        past_varint(d, body)
    } else {
        body
    };
    Some(body + local)
}

fn parts(d: &[u8]) -> Parts {
    let pages = (d.len() / PS) as u32;
    let trunk = be32(d, 32);
    let mut live: Vec<u32> = (2..=pages).collect();
    let mut t = trunk;
    while t != 0 {
        let leaves = (0..be32(d, at(t) + 4) as usize).map(|i| be32(d, at(t) + 8 + 4 * i));
        let free: Vec<u32> = leaves.chain([t]).collect();
        live.retain(|p| !free.contains(p));
        t = be32(d, at(t));
    }
    let interior = |kind: u8| {
        let all = live.iter().copied().filter(|p| d[at(*p)] == kind);
        all.max_by_key(|p| be16(d, at(*p) + 3))
            .expect("an interior page")
    };
    let (root, index_root) = (interior(5), interior(2));
    let child = |p: u32, slot| be32(d, cell(d, p, slot));
    let right = be32(d, at(root) + 8);
    let mut leaves: Vec<u32> = (0..be16(d, at(root) + 3)).map(|i| child(root, i)).collect();
    leaves.push(right);
    let mut found = None;
    for leaf in leaves {
        for slot in 0..be16(d, at(leaf) + 3) {
            let c = cell(d, leaf, slot);
            if let (Some(link), None) = (first_overflow(d, 13, c), found) {
                found = Some((leaf, c, be32(d, link)));
            }
        }
    }
    let (spilled, spilled_cell, overflow) = found.expect("a cell with an overflow page");
    // The column `a` and the row number are both stored, so its records hold three integers.
    let numbers = |p: &u32| {
        let c = cell(d, *p, 0);
        d[at(*p)] == 10 && be16(d, at(*p) + 3) > 1 && d[c + 1] == 4 && d[c + 3] < 10
    };
    let number_leaf = live
        .iter()
        .copied()
        .find(numbers)
        .expect("a leaf of numbers");
    Parts {
        pages,
        trunk,
        root,
        children: [child(root, 0), child(root, 1)],
        index_root,
        index_leaf: child(index_root, 0),
        number_leaf,
        spilled,
        spilled_cell,
        overflow,
    }
}

type Damage = fn(&mut Vec<u8>, &Parts);

/// Contradictions in the database file.
const DATABASE: &[(&str, Damage)] = &[
    ("empty file", |d, _| d.clear()),
    ("one byte", |d, _| d.truncate(1)),
    ("half a header", |d, _| d.truncate(50)),
    ("header only", |d, _| d.truncate(100)),
    ("one page less a byte", |d, _| d.truncate(PS - 1)),
    ("first page only", |d, _| d.truncate(PS)),
    ("cut inside page two", |d, _| d.truncate(PS + 7)),
    ("last byte missing", |d, _| d.truncate(d.len() - 1)),
    ("last page missing", |d, _| d.truncate(d.len() - PS)),
    ("half of the pages missing", |d, p| {
        d.truncate(at(p.pages / 2))
    }),
    ("a page too many", |d, _| d.resize(d.len() + PS, 0)),
    ("page size 0", |d, _| put16(d, 16, 0)),
    ("page size 1, which means 65536", |d, _| put16(d, 16, 1)),
    ("page size 513", |d, _| put16(d, 16, 513)),
    ("page size 256", |d, _| put16(d, 16, 256)),
    ("page size 1024", |d, _| put16(d, 16, 1024)),
    ("32 reserved bytes", |d, _| d[20] = 32),
    ("33 reserved bytes", |d, _| d[20] = 33),
    ("255 reserved bytes", |d, _| d[20] = 255),
    ("page count 0", |d, _| put32(d, 28, 0)),
    ("page count 1", |d, _| put32(d, 28, 1)),
    ("page count one short", |d, p| put32(d, 28, p.pages - 1)),
    ("page count one over", |d, p| put32(d, 28, p.pages + 1)),
    ("page count at its limit", |d, _| put32(d, 28, u32::MAX - 1)),
    ("page count 2^32-1", |d, _| put32(d, 28, u32::MAX)),
    ("page count of an old writer", |d, _| put32(d, 92, 0)),
    ("change counter 2^32-1", |d, _| {
        put32(d, 24, u32::MAX);
        put32(d, 92, u32::MAX);
    }),
    ("schema cookie 2^32-1", |d, _| put32(d, 40, u32::MAX)),
    ("auto-vacuum with no pointer map", |d, p| {
        put32(d, 52, p.root)
    }),
    ("freelist trunk is page 1", |d, _| put32(d, 32, 1)),
    ("freelist trunk past the end", |d, p| {
        put32(d, 32, p.pages + 1)
    }),
    ("freelist trunk 2^32-1", |d, _| put32(d, 32, u32::MAX)),
    ("freelist trunk is a table", |d, p| put32(d, 32, p.root)),
    ("freelist trunk 0 with a count", |d, _| put32(d, 32, 0)),
    ("freelist count 0 with a trunk", |d, _| put32(d, 36, 0)),
    ("freelist count one over", |d, _| {
        let n = be32(d, 36);
        put32(d, 36, n + 1);
    }),
    ("freelist count 1", |d, _| put32(d, 36, 1)),
    ("freelist count 2^32-1", |d, _| put32(d, 36, u32::MAX)),
    ("trunk links to itself", |d, p| {
        put32(d, at(p.trunk), p.trunk)
    }),
    ("trunk links past the end", |d, p| {
        put32(d, at(p.trunk), p.pages + 9)
    }),
    ("trunk links to page 1", |d, p| put32(d, at(p.trunk), 1)),
    ("trunk with 0 leaves", |d, p| put32(d, at(p.trunk) + 4, 0)),
    ("trunk one leaf over its page", |d, p| {
        put32(d, at(p.trunk) + 4, PS as u32 / 4 - 1)
    }),
    ("trunk with 2^32-1 leaves", |d, p| {
        put32(d, at(p.trunk) + 4, u32::MAX)
    }),
    ("trunk with 2^30 leaves", |d, p| {
        put32(d, at(p.trunk) + 4, 1 << 30)
    }),
    ("every free leaf is 0", |d, p| {
        d[at(p.trunk) + 8..at(p.trunk) + PS].fill(0)
    }),
    ("every free leaf is 2^32-1", |d, p| {
        d[at(p.trunk) + 8..at(p.trunk) + PS].fill(0xff)
    }),
    ("free leaves are the trunk", |d, p| {
        (2..PS / 4).for_each(|i| put32(d, at(p.trunk) + 4 * i, p.trunk));
    }),
    ("free leaves are a table", |d, p| {
        (2..PS / 4).for_each(|i| put32(d, at(p.trunk) + 4 * i, p.children[0]));
    }),
    ("root is its own first child", |d, p| {
        let c = cell(d, p.root, 0);
        put32(d, c, p.root);
    }),
    ("root is its own last child", |d, p| {
        put32(d, at(p.root) + 8, p.root)
    }),
    ("a child is a copy of the root", |d, p| {
        d.copy_within(at(p.root)..at(p.root) + PS, at(p.children[0]))
    }),
    ("two children are one page", |d, p| {
        let c = cell(d, p.root, 1);
        put32(d, c, p.children[0]);
    }),
    ("child 0", |d, p| {
        let c = cell(d, p.root, 1);
        put32(d, c, 0);
    }),
    ("child is page 1", |d, p| {
        let c = cell(d, p.root, 1);
        put32(d, c, 1);
    }),
    ("child past the end", |d, p| {
        let c = cell(d, p.root, 1);
        put32(d, c, p.pages + 1);
    }),
    ("child 2^32-1", |d, p| {
        let c = cell(d, p.root, 1);
        put32(d, c, u32::MAX);
    }),
    ("child is a free page", |d, p| {
        let c = cell(d, p.root, 1);
        put32(d, c, p.trunk);
    }),
    ("child is an index page", |d, p| {
        let c = cell(d, p.root, 1);
        put32(d, c, p.index_leaf);
    }),
    ("last child 0", |d, p| put32(d, at(p.root) + 8, 0)),
    ("last child 2^32-1", |d, p| {
        put32(d, at(p.root) + 8, u32::MAX)
    }),
    ("dividers out of order", |d, p| {
        let (a, b) = (cell(d, p.root, 0) + 4, cell(d, p.root, 1) + 4);
        d.swap(a, b);
    }),
    ("root with no cells", |d, p| put16(d, at(p.root) + 3, 0)),
    ("root with 65535 cells", |d, p| {
        put16(d, at(p.root) + 3, 0xffff)
    }),
    ("root of no known kind", |d, p| d[at(p.root)] = 7),
    ("leaf with no cells", |d, p| {
        put16(d, at(p.children[0]) + 3, 0)
    }),
    ("leaf one cell over", |d, p| {
        let n = be16(d, at(p.children[0]) + 3);
        put16(d, at(p.children[0]) + 3, n + 1);
    }),
    ("leaf with 65535 cells", |d, p| {
        put16(d, at(p.children[0]) + 3, 0xffff)
    }),
    ("cells start at 0", |d, p| {
        put16(d, at(p.children[0]) + 5, 0)
    }),
    ("cells start inside the header", |d, p| {
        put16(d, at(p.children[0]) + 5, 4)
    }),
    ("cells start at the page end", |d, p| {
        put16(d, at(p.children[0]) + 5, PS)
    }),
    ("cells start past the page", |d, p| {
        put16(d, at(p.children[0]) + 5, 0xffff)
    }),
    ("cell pointer 0", |d, p| put16(d, at(p.children[0]) + 10, 0)),
    ("cell pointer into the header", |d, p| {
        put16(d, at(p.children[0]) + 10, 9)
    }),
    ("cell pointer at the last byte", |d, p| {
        put16(d, at(p.children[0]) + 10, PS - 1)
    }),
    ("cell pointer three from the end", |d, p| {
        put16(d, at(p.children[0]) + 10, PS - 3)
    }),
    ("cell pointer 65535", |d, p| {
        put16(d, at(p.children[0]) + 10, 0xffff)
    }),
    ("two pointers to one cell", |d, p| {
        let a = be16(d, at(p.children[0]) + 8);
        put16(d, at(p.children[0]) + 10, a);
    }),
    ("cells out of order", |d, p| {
        let h = at(p.children[0]);
        d.swap(h + 8, h + 10);
        d.swap(h + 9, h + 11);
    }),
    ("free block is itself", |d, p| {
        for c in p.children {
            let block = be16(d, at(c) + 5);
            put16(d, at(c) + 1, block);
            put16(d, at(c) + block, block);
            put16(d, at(c) + block + 2, 4);
        }
    }),
    ("free block before the cells", |d, p| {
        put16(d, at(p.children[0]) + 1, 9)
    }),
    ("free block at the page end", |d, p| {
        put16(d, at(p.children[0]) + 1, PS - 2)
    }),
    ("free block of 65535 bytes", |d, p| {
        for c in p.children {
            put16(d, at(c) + 1, PS - 8);
            put(d, at(c) + PS - 8, &[0, 0, 0xff, 0xff]);
        }
    }),
    ("free block of 0 bytes", |d, p| {
        for c in p.children {
            put16(d, at(c) + 1, PS - 8);
            put(d, at(c) + PS - 8, &[0, 0, 0, 0]);
        }
    }),
    ("255 fragment bytes", |d, p| d[at(p.children[0]) + 7] = 255),
    ("60 fragment bytes", |d, p| d[at(p.children[0]) + 7] = 60),
    ("record of 0 bytes", |d, p| {
        let c = cell(d, p.children[0], 1);
        d[c] = 0;
    }),
    ("record of 127 bytes", |d, p| {
        let c = cell(d, p.children[0], 0);
        d[c] = 127;
    }),
    ("record of 2^64-1 bytes", |d, p| {
        put(d, p.spilled_cell, &[0xff; 9])
    }),
    ("record of 2^31-1 bytes", |d, p| {
        put(d, p.spilled_cell, &[0x87, 0xff, 0xff, 0xff, 0x7f])
    }),
    ("record one page longer", |d, p| d[p.spilled_cell] += 4),
    ("record header of 0 bytes", |d, p| {
        let c = past_varint(d, past_varint(d, cell(d, p.children[0], 0)));
        d[c] = 0;
    }),
    ("record header longer than the record", |d, p| {
        let c = past_varint(d, past_varint(d, cell(d, p.children[0], 0)));
        d[c] = 0x7f;
    }),
    ("column longer than the record", |d, p| {
        let c = past_varint(d, past_varint(d, cell(d, p.children[0], 0)));
        d[c + 2] = 0x7f;
    }),
    ("column of a reserved type", |d, p| {
        let c = past_varint(d, past_varint(d, cell(d, p.children[0], 0)));
        d[c + 3] = 10;
    }),
    ("row number of nine bytes", |d, p| {
        let c = past_varint(d, cell(d, p.children[0], 0));
        put(d, c, &[0xff; 9]);
    }),
    ("overflow page links to itself", |d, p| {
        put32(d, at(p.overflow), p.overflow)
    }),
    ("overflow page links to its leaf", |d, p| {
        put32(d, at(p.overflow), p.spilled)
    }),
    ("overflow page links past the end", |d, p| {
        put32(d, at(p.overflow), p.pages + 1)
    }),
    ("overflow page links to 2^32-1", |d, p| {
        put32(d, at(p.overflow), u32::MAX)
    }),
    ("overflow chain ends early", |d, p| {
        put32(d, at(p.overflow), 0)
    }),
    ("overflow page links to page 1", |d, p| {
        put32(d, at(p.overflow), 1)
    }),
    ("index root is its own child", |d, p| {
        let c = cell(d, p.index_root, 0);
        put32(d, c, p.index_root);
        put32(d, at(p.index_root) + 8, p.index_root);
    }),
    ("index leaf is a table leaf", |d, p| {
        d[at(p.index_leaf)] = 13
    }),
    ("index record too long", |d, p| {
        let c = cell(d, p.index_leaf, 0);
        d[c] = 0x7f;
    }),
    ("index record of 0 bytes", |d, p| {
        let c = cell(d, p.index_leaf, 0);
        d[c] = 0;
    }),
    ("index cells out of order", |d, p| {
        let h = at(p.index_leaf);
        d.swap(h + 8, h + 10);
        d.swap(h + 9, h + 11);
    }),
    ("leaf repeated in the place of the one before", |d, p| {
        d.copy_within(at(p.children[1])..at(p.children[1]) + PS, at(p.children[0]));
    }),
    ("free block inside a cell", |d, p| {
        let c = cell(d, p.children[0], 0) - at(p.children[0]);
        put16(d, at(p.children[0]) + 1, c + 1);
        put(d, at(p.children[0]) + c + 1, &[0, 0, 0, 4]);
    }),
    ("free block moved into a cell", |d, p| {
        block_into_cell(d, p.root)
    }),
    ("free blocks out of order", |d, p| {
        for c in p.children {
            put16(d, at(c) + 1, PS - 8);
            put(d, at(c) + PS - 8, &[1, 0xf0, 0, 4]);
            put(d, at(c) + PS - 16, &[0, 0, 0, 4]);
        }
    }),
    ("free blocks that overlap", |d, p| {
        for c in p.children {
            put16(d, at(c) + 1, PS - 16);
            put(d, at(c) + PS - 16, &[1, 0xf8, 0, 12]);
            put(d, at(c) + PS - 8, &[0, 0, 0, 4]);
        }
    }),
    ("cell pointer into the cell before", |d, p| {
        let a = be16(d, at(p.children[0]) + 8);
        put16(d, at(p.children[0]) + 10, a + 2);
    }),
    ("more fragments than unused bytes", |d, p| {
        let h = at(p.children[0]);
        let first = (0..be16(d, h + 3)).map(|i| be16(d, h + 8 + 2 * i)).min();
        put16(d, h + 5, first.expect("a cell"));
        d[h + 7] += 5;
    }),
    ("record header longer than a page", |d, p| {
        let c = past_varint(d, past_varint(d, p.spilled_cell));
        put(d, c, &[0x84, 0x01]);
    }),
    ("record header of 2^64-1 bytes", |d, p| {
        let c = past_varint(d, past_varint(d, p.spilled_cell));
        put(d, c, &[0xff; 9]);
    }),
    ("more columns than the table has", |d, p| {
        let c = past_varint(d, past_varint(d, cell(d, p.children[0], 0)));
        d[c] += 1;
    }),
    ("row number stored twice", |d, p| {
        let c = past_varint(d, past_varint(d, cell(d, p.children[0], 0)));
        d[c + 1] = 8;
    }),
    ("numbers out of order in an index", |d, p| {
        let h = at(p.number_leaf);
        d.swap(h + 8, h + 10);
        d.swap(h + 9, h + 11);
    }),
    ("index entries of other rows", |d, p| {
        for slot in 0..be16(d, at(p.number_leaf) + 3) {
            let c = cell(d, p.number_leaf, slot);
            let end = c + 1 + usize::from(d[c]);
            d[end - 1] ^= 1;
        }
    }),
    ("index of numbers in the place of another", |d, p| {
        d.copy_within(at(p.number_leaf)..at(p.number_leaf) + PS, at(p.index_leaf));
    }),
    ("overflow chain goes on past its end", |d, p| {
        let mut last = p.overflow;
        while be32(d, at(last)) != 0 {
            last = be32(d, at(last));
        }
        put32(d, at(last), p.trunk);
    }),
    ("divider below the rows of its child", |d, p| {
        let c = cell(d, p.root, 0) + 4;
        assert!((8..128).contains(&d[c]));
        d[c] -= 5;
    }),
    ("index entry with text for its row number", |d, p| {
        let c = cell(d, p.number_leaf, 0);
        assert_eq!(d[c + 4], 1);
        d[c + 4] = 15;
    }),
    ("index entry with a column less", |d, p| {
        // The type of the last column becomes the first byte of a longer number.
        let c = cell(d, p.number_leaf, 0);
        assert_eq!(d[c + 1..c + 5], [4, 8, 1, 1]);
        put(d, c + 1, &[3, 8, 3]);
    }),
    ("rows with a column more than the table", |d, _| {
        schema_text(d, b", d BLOB)", b")        ")
    }),
    ("schema row of an unknown kind", |d, _| {
        schema_text(d, b"tablett", b"tabeltt")
    }),
    ("schema row with two names", |d, _| {
        schema_text(d, b"tablett", b"tablext")
    }),
    ("schema row with another name than its text", |d, _| {
        schema_text(d, b"tablett", b"tablexx")
    }),
    ("schema index with another name than its text", |d, _| {
        schema_text(d, b"INDEX t_cb", b"INDEX t_cc");
    }),
    ("schema index of a table that is not there", |d, _| {
        schema_text(d, b"ON t(c, b)", b"ON x(c, b)")
    }),
    ("two schema rows of one name", |d, _| {
        schema_text(d, b"indext_ca", b"indext_cb");
        schema_text(d, b"INDEX t_ca", b"INDEX t_cb");
    }),
    ("child whose divider runs off the page", |d, p| {
        put16(d, at(p.root) + 12, PS - 5);
        put32(d, at(p.root) + PS - 5, p.children[0]);
        d[at(p.root) + PS - 1] = 0xff;
    }),
    ("more fragments than all the cells take", |d, p| {
        let h = at(p.children[0]);
        let last = (0..be16(d, h + 3)).map(|i| be16(d, h + 8 + 2 * i)).max();
        let last = last.expect("a cell");
        assert!(PS - last < 60);
        put(d, h + 1, &[0, 0, 0, 1]);
        put16(d, h + 5, last);
        d[h + 7] = 60;
        put16(d, h + 8, last);
    }),
    ("clustered table with no key", |d, _| {
        schema_text(d, b"TEXT PRIMARY KEY", b"TEXT            ")
    }),
    ("table with no readable column", |d, _| {
        schema_text(d, b" KEY, b TEXT, c INT, d BLOB)", &[2; 28]);
    }),
    ("schema root of an index is 0", |d, _| index_root(d, 0)),
    ("schema root of an index is 1", |d, _| index_root(d, 1)),
    ("schema format 2", |d, _| put32(d, 44, 2)),
    ("schema format 5", |d, _| put32(d, 44, 5)),
    ("schema with 65535 cells", |d, _| put16(d, 103, 0xffff)),
    ("schema cell pointer before the header", |d, _| {
        put16(d, 108, 40)
    }),
    ("schema free block before the header", |d, _| {
        put16(d, 101, 20)
    }),
    ("schema root of the table is 0", |d, p| {
        schema_root(d, p.root, 0)
    }),
    ("schema root of the table is 1", |d, p| {
        schema_root(d, p.root, 1)
    }),
    ("schema root of the table is the index", |d, p| {
        schema_root(d, p.root, p.index_root as u8)
    }),
    ("schema root of the table is free", |d, p| {
        schema_root(d, p.root, p.trunk as u8)
    }),
];

/// The root number is the one byte before the text of the statement.
fn schema_root(d: &mut [u8], from: u32, to: u8) {
    let sql = b"CREATE TABLE t(";
    let i = (0..PS - sql.len())
        .find(|i| d[*i..].starts_with(sql))
        .expect("the schema row");
    assert_eq!(u32::from(d[i - 1]), from);
    d[i - 1] = to;
}

fn index_root(d: &mut [u8], to: u8) {
    let sql = b"CREATE INDEX t_cb";
    let i = (0..PS - sql.len())
        .find(|i| d[*i..].starts_with(sql))
        .expect("the schema row");
    d[i - 1] = to;
}

/// Moves the only free block of a leaf into the zeros at the end of a cell. The page still
/// adds up to its size, the rows are still in order, and only the overlap is wrong.
fn block_into_cell(d: &mut [u8], root: u32) {
    for i in 0..be16(d, at(root) + 3) {
        let h = at(be32(d, cell(d, root, i)));
        let block = be16(d, h + 1);
        if block == 0 || be16(d, h + block) != 0 {
            continue;
        }
        let size = be16(d, h + block + 2);
        for slot in 0..be16(d, h + 3) {
            let c = h + be16(d, h + 8 + 2 * slot);
            let end = past_varint(d, past_varint(d, c)) + usize::from(d[c]);
            if d[c] < 0x80 && end >= size + 12 + c && d[end - size..end].iter().all(|b| *b == 0) {
                put16(d, h + 1, end - size - h);
                put16(d, end - size + 2, size);
                return;
            }
        }
    }
    panic!("no leaf with one free block and room for it");
}

/// Replaces text of the schema by other text of the same length.
fn schema_text(d: &mut [u8], from: &[u8], to: &[u8]) {
    assert_eq!(from.len(), to.len());
    let i = (0..=PS - from.len())
        .find(|i| d[*i..].starts_with(from))
        .expect("the text");
    put(d, i, to);
}

/// Each damaged database is read whole, searched, checked, changed in place, grown, shrunk
/// and rebuilt.
const SCRIPTS: &[&str] = &[
    "SELECT count(*), sum(c), sum(length(d)) FROM t; SELECT count(*) FROM w",
    "SELECT b FROM t WHERE a = 4; SELECT a FROM t WHERE c = 5 ORDER BY a DESC; SELECT v FROM w WHERE k > 'key08'",
    "PRAGMA integrity_check",
    "INSERT INTO t VALUES(5, 'n', 1, zeroblob(90)); INSERT INTO t(b, d) VALUES('m', zeroblob(3000))",
    "DELETE FROM t WHERE a < 60; UPDATE t SET b = b || 'xyz', d = zeroblob(600) WHERE a < 90",
    "VACUUM",
];

/// Contradictions of a database with a pointer map, which is page 2.
const POINTER_MAP: &[(&str, Damage)] = &[
    ("intact", |_, _| {}),
    ("pointer map of zeros", |d, _| d[at(2)..at(3)].fill(0)),
    ("pointer map of 255s", |d, _| d[at(2)..at(3)].fill(0xff)),
    ("pointer map entry of an unknown kind", |d, p| {
        d[map_entry(p.root)] = 9
    }),
    ("pointer map entry with another parent", |d, p| {
        put32(d, map_entry(p.children[0]) + 1, p.index_root);
    }),
    ("pointer map entry that is its own parent", |d, p| {
        put32(d, map_entry(p.children[0]) + 1, p.children[0]);
    }),
    ("pointer map entry of a parent past the end", |d, p| {
        put32(d, map_entry(p.overflow) + 1, u32::MAX);
    }),
    ("used page is free in the pointer map", |d, p| {
        d[map_entry(p.children[0])] = 2
    }),
    ("child is the pointer map", |d, p| {
        let c = cell(d, p.root, 1);
        put32(d, c, 2);
    }),
    ("overflow page links to the pointer map", |d, p| {
        put32(d, at(p.overflow), 2)
    }),
    ("freelist trunk is the pointer map", |d, _| put32(d, 32, 2)),
    ("free leaf is the pointer map", |d, p| {
        put32(d, at(p.trunk) + 8, 2)
    }),
    ("root of the table is the pointer map", |d, p| {
        schema_root(d, p.root, 2)
    }),
    ("largest root 1", |d, _| put32(d, 52, 1)),
    ("largest root is the pointer map", |d, _| put32(d, 52, 2)),
    ("largest root past the end", |d, p| {
        put32(d, 52, p.pages + 1)
    }),
    ("largest root 2^32-1", |d, _| put32(d, 52, u32::MAX)),
    ("largest root 0", |d, _| put32(d, 52, 0)),
    ("vacuum mode 2^32-1", |d, _| put32(d, 64, u32::MAX)),
    ("cut after the pointer map", |d, _| d.truncate(at(3))),
    ("last page missing", |d, p| d.truncate(at(p.pages))),
];

/// Where the pointer map holds the kind and the parent of a page.
fn map_entry(page: u32) -> usize {
    at(2) + 5 * (page as usize - 3)
}

/// A database with `PRAGMA auto_vacuum` 1 or 2, which the engine reads but does not make: a
/// plain one whose pages from 2 on move up by one, with the pointer map in front of them.
fn auto_vacuum(dir: &Scratch, mode: u32) -> (Vec<u8>, Parts) {
    let plain = fixture(dir, PS, 3_000);
    let mut d = plain[..PS].to_vec();
    d.resize(2 * PS, 0);
    d.extend(&plain[PS..]);
    let pages = (d.len() / PS) as u32;
    assert!(pages < 2 + PS as u32 / 5, "one page of pointer map");
    let up = |d: &mut [u8], i: usize| {
        let page = be32(d, i);
        if page != 0 {
            put32(d, i, page + 1);
        }
        be32(d, i)
    };
    put32(&mut d, 28, pages);
    let mut roots = Vec::new();
    for slot in 0..be16(&d, 103) {
        let row = be16(&d, 108 + 2 * slot);
        let sql = (row..PS)
            .find(|i| d[*i..].starts_with(b"CREATE "))
            .expect("a schema row");
        d[sql - 1] += 1;
        roots.push(u32::from(d[sql - 1]));
    }
    put32(&mut d, 52, *roots.iter().max().expect("a root"));
    put32(&mut d, 64, mode - 1);
    let mut trunk = up(&mut d, 32);
    let mut free = Vec::new();
    while trunk != 0 {
        free.push(trunk);
        for i in 0..be32(&d, at(trunk) + 4) as usize {
            free.push(up(&mut d, at(trunk) + 8 + 4 * i));
        }
        trunk = up(&mut d, at(trunk));
    }
    let map = |d: &mut [u8], page: u32, kind: u8, parent: u32| {
        d[map_entry(page)] = kind;
        put32(d, map_entry(page) + 1, parent);
    };
    for page in free {
        map(&mut d, page, 2, 0);
    }
    let mut todo = roots.clone();
    roots.iter().for_each(|r| map(&mut d, *r, 1, 0));
    while let Some(page) = todo.pop() {
        let kind = d[at(page)];
        let inner = matches!(kind, 2 | 5);
        for slot in 0..be16(&d, at(page) + 3) {
            let mut c = cell(&d, page, slot);
            if inner {
                let child = up(&mut d, c);
                map(&mut d, child, 5, page);
                todo.push(child);
                c += 4;
            }
            if let Some(link) = first_overflow(&d, kind, c) {
                let mut from = page;
                let mut next = up(&mut d, link);
                let mut role = 3;
                while next != 0 {
                    map(&mut d, next, role, from);
                    (from, role) = (next, 4);
                    next = up(&mut d, at(next));
                }
            }
        }
        if inner {
            let child = up(&mut d, at(page) + 8);
            map(&mut d, child, 5, page);
            todo.push(child);
        }
    }
    let p = parts(&d);
    (d, p)
}

const NONCE: u32 = 0x0102_0304;
const SALT: [u32; 2] = [0x1234_5678, 0x9abc_def0];
const FRAME: usize = 24 + PS;

fn wal_sum(b: &[u8], (mut x, mut y): (u32, u32), big: bool) -> (u32, u32) {
    for w in b.as_chunks::<8>().0 {
        let word = |i: usize| {
            let v = [w[i], w[i + 1], w[i + 2], w[i + 3]];
            if big {
                u32::from_be_bytes(v)
            } else {
                u32::from_le_bytes(v)
            }
        };
        x = x.wrapping_add(word(0)).wrapping_add(y);
        y = y.wrapping_add(word(4)).wrapping_add(x);
    }
    (x, y)
}

/// Recomputes every checksum of a log, so that only the damage inside it can be noticed.
fn sign(w: &mut [u8]) {
    if w.len() < 32 {
        return;
    }
    let big = w[3] & 1 == 1;
    let mut sum = wal_sum(&w[..24], (0, 0), big);
    put32(w, 24, sum.0);
    put32(w, 28, sum.1);
    for f in w[32..].as_chunks_mut::<FRAME>().0 {
        sum = wal_sum(&f[24..], wal_sum(&f[..8], sum, big), big);
        put32(f, 16, sum.0);
        put32(f, 20, sum.1);
    }
}

/// A log of the given pages of `d` in two transactions.
fn wal_of(d: &[u8], pages: &[u32]) -> Vec<u8> {
    let mut w = Vec::new();
    for x in [0x377f_0682, 3_007_000, PS as u32, 0, SALT[0], SALT[1], 0, 0] {
        w.extend(x.to_be_bytes());
    }
    for (i, p) in pages.iter().enumerate() {
        let ends = i == 1 || i + 1 == pages.len();
        let size = if ends { (d.len() / PS) as u32 } else { 0 };
        for x in [*p, size, SALT[0], SALT[1], 0, 0] {
            w.extend(x.to_be_bytes());
        }
        w.extend(&d[at(*p)..at(*p) + PS]);
    }
    sign(&mut w);
    w
}

/// The offset of frame `i` of a log.
fn frame(i: usize) -> usize {
    32 + i * FRAME
}

/// Contradictions in a log of pages 1, the root, two leaves, an overflow page and page 1.
const LOG: &[(&str, Damage)] = &[
    ("intact log", |_, _| {}),
    ("intact big-endian log", |w, _| {
        w[3] |= 1;
        sign(w);
    }),
    ("empty log", |w, _| w.clear()),
    ("half a log header", |w, _| w.truncate(17)),
    ("log header only", |w, _| w.truncate(32)),
    ("half a frame header", |w, _| w.truncate(frame(0) + 11)),
    ("half a frame", |w, _| w.truncate(frame(2) + 200)),
    ("last byte of the log missing", |w, _| {
        w.truncate(w.len() - 1)
    }),
    ("half of a transaction", |w, _| w.truncate(frame(4))),
    ("unknown log magic", |w, _| w[0] = 0),
    ("unknown log version", |w, _| {
        put32(w, 4, 3_007_001);
        sign(w);
    }),
    ("log page size 0", |w, _| {
        put32(w, 8, 0);
        sign(w);
    }),
    ("log page size 1024", |w, _| {
        put32(w, 8, 1024);
        sign(w);
    }),
    ("log page size 2^31", |w, _| {
        put32(w, 8, 1 << 31);
        sign(w);
    }),
    ("checkpoint number 2^32-1", |w, _| {
        put32(w, 12, u32::MAX);
        sign(w);
    }),
    ("bad log header checksum", |w, _| w[25] ^= 1),
    ("bad checksum of the first frame", |w, _| {
        w[frame(0) + 17] ^= 1
    }),
    ("bad checksum of the third frame", |w, _| {
        w[frame(2) + 17] ^= 1
    }),
    ("other salt in the third frame", |w, _| w[frame(2) + 9] ^= 1),
    ("frame of page 0", |w, _| {
        put32(w, frame(3), 0);
        sign(w);
    }),
    ("frame of page 2^32-1", |w, _| {
        put32(w, frame(3), u32::MAX);
        sign(w);
    }),
    ("frame past the committed size", |w, p| {
        put32(w, frame(3), p.pages + 5);
        sign(w);
    }),
    ("commit of 1 page", |w, _| {
        put32(w, frame(5) + 4, 1);
        sign(w);
    }),
    ("commit one page short", |w, p| {
        put32(w, frame(5) + 4, p.pages - 1);
        sign(w);
    }),
    ("commit one page over", |w, p| {
        put32(w, frame(5) + 4, p.pages + 1);
        sign(w);
    }),
    ("commit of 2^32-1 pages", |w, _| {
        put32(w, frame(5) + 4, u32::MAX);
        sign(w);
    }),
    ("no commit", |w, _| {
        put32(w, frame(1) + 4, 0);
        put32(w, frame(5) + 4, 0);
        sign(w);
    }),
    ("logged page 1 with another page size", |w, _| {
        put16(w, frame(5) + 24 + 16, 1024);
        sign(w);
    }),
    ("logged page 1 with another page count", |w, _| {
        put32(w, frame(5) + 24 + 28, u32::MAX);
        sign(w);
    }),
    ("logged root is its own child", |w, p| {
        put32(w, frame(1) + 24 + 8, p.root);
        sign(w);
    }),
    ("logged leaf with 65535 cells", |w, _| {
        put16(w, frame(2) + 24 + 3, 0xffff);
        sign(w);
    }),
    ("logged overflow page links to itself", |w, p| {
        put32(w, frame(4) + 24, p.overflow);
        sign(w);
    }),
];

const LOG_SCRIPTS: &[&str] = &[
    "SELECT count(*), sum(c), sum(length(d)) FROM t; PRAGMA integrity_check",
    "INSERT INTO t VALUES(5, 'n', 1, zeroblob(900)); DELETE FROM t WHERE a > 100; SELECT count(*) FROM t",
    "PRAGMA wal_checkpoint(TRUNCATE); SELECT count(*) FROM t",
];

const RECORD: usize = PS + 8;

/// The offset of record `i` of a journal.
fn record(i: usize) -> usize {
    PS + i * RECORD
}

/// Sums every 200th byte of a page, as the journal does.
fn page_sum(page: &[u8]) -> u32 {
    let picked = (1..PS - 199).rev().step_by(200);
    picked.fold(NONCE, |s, i| s.wrapping_add(page[i].into()))
}

/// The journal of a transaction that changed the given pages of `d`.
fn journal_of(d: &[u8], pages: &[u32]) -> Vec<u8> {
    let mut j = vec![0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7];
    for x in [
        pages.len() as u32,
        NONCE,
        (d.len() / PS) as u32,
        PS as u32,
        PS as u32,
    ] {
        j.extend(x.to_be_bytes());
    }
    j.resize(PS, 0);
    for p in pages {
        let page = &d[at(*p)..at(*p) + PS];
        j.extend(p.to_be_bytes());
        j.extend(page);
        j.extend(page_sum(page).to_be_bytes());
    }
    j
}

/// Contradictions in a hot journal of page 1, the root and two leaves.
const JOURNAL: &[(&str, Damage)] = &[
    ("intact journal", |_, _| {}),
    ("empty journal", |j, _| j.clear()),
    ("half a journal header", |j, _| j.truncate(15)),
    ("journal cut in its sector", |j, _| j.truncate(300)),
    ("journal header only", |j, _| j.truncate(PS)),
    ("half a journal record", |j, _| j.truncate(record(1) + 100)),
    ("last byte of the journal missing", |j, _| {
        j.truncate(j.len() - 1)
    }),
    ("zeroed journal header", |j, _| j[..PS].fill(0)),
    ("unknown journal magic", |j, _| j[3] ^= 1),
    ("journal of 0 records", |j, _| put32(j, 8, 0)),
    ("journal one record short", |j, _| put32(j, 8, 3)),
    ("journal one record over", |j, _| put32(j, 8, 5)),
    ("journal of 2^32-2 records", |j, _| {
        put32(j, 8, u32::MAX - 1)
    }),
    ("journal of as many records as fit", |j, _| {
        put32(j, 8, u32::MAX)
    }),
    ("journal of as many records as fit, cut", |j, _| {
        put32(j, 8, u32::MAX);
        j.truncate(record(3) + 40);
    }),
    ("other nonce", |j, _| put32(j, 12, NONCE + 1)),
    ("database of 0 pages before", |j, _| put32(j, 16, 0)),
    ("database of 1 page before", |j, _| put32(j, 16, 1)),
    ("database one page longer before", |j, p| {
        put32(j, 16, p.pages + 1)
    }),
    ("database of 2^32-1 pages before", |j, _| {
        put32(j, 16, u32::MAX)
    }),
    ("sector size 0", |j, _| put32(j, 20, 0)),
    ("sector size 1", |j, _| put32(j, 20, 1)),
    ("sector size 513", |j, _| put32(j, 20, 513)),
    ("sector size 65536", |j, _| put32(j, 20, 65_536)),
    ("sector size 2^31", |j, _| put32(j, 20, 1 << 31)),
    ("journal page size 0", |j, _| put32(j, 24, 0)),
    ("journal page size 1024", |j, _| put32(j, 24, 1024)),
    ("journal page size 2^31", |j, _| put32(j, 24, 1 << 31)),
    ("record of page 0", |j, _| put32(j, record(2), 0)),
    ("record of page 2^32-1", |j, _| {
        put32(j, record(2), u32::MAX)
    }),
    ("record past the old end", |j, p| {
        put32(j, record(2), p.pages + 1)
    }),
    ("two records of one page", |j, p| {
        put32(j, record(2), p.root)
    }),
    ("bad record checksum", |j, _| j[record(2) + 4 + PS] ^= 1),
    ("journaled page 1 is not a database", |j, _| {
        j[record(0) + 4] ^= 1;
        resum(j, 0);
    }),
    ("journaled root is its own child", |j, p| {
        put32(j, record(1) + 4 + 8, p.root);
        resum(j, 1);
    }),
    ("second header after the records", |j, _| {
        let head = j[..PS].to_vec();
        j.resize(j.len().next_multiple_of(PS), 0);
        j.extend(head);
    }),
];

fn resum(j: &mut [u8], i: usize) {
    let r = record(i);
    let sum = page_sum(&j[r + 4..r + 4 + PS]);
    put32(j, r + 4 + PS, sum);
}

const JOURNAL_SCRIPTS: &[&str] = &[
    "SELECT count(*), sum(c) FROM t; PRAGMA integrity_check",
    "INSERT INTO t VALUES(5, 'n', 1, zeroblob(900)); SELECT count(*), sum(c) FROM t",
];

struct Case {
    name: String,
    before: Files,
    sql: &'static str,
}

fn named_cases(dir: &Scratch) -> Vec<Case> {
    let whole = fixture(dir, PS, 40_000);
    let p = parts(&whole);
    let mut all = Vec::new();
    let mut add = |name: &str, scripts: &[&'static str], before: Files| {
        for (i, sql) in scripts.iter().enumerate() {
            all.push(Case {
                name: format!("{name} / {i}"),
                before: before.clone(),
                sql,
            });
        }
    };
    add(
        "intact",
        SCRIPTS,
        Files {
            db: whole.clone(),
            ..Files::default()
        },
    );
    for (name, damage) in DATABASE {
        let mut db = whole.clone();
        damage(&mut db, &p);
        assert!(db != whole, "{name}: changed nothing");
        add(
            name,
            SCRIPTS,
            Files {
                db,
                ..Files::default()
            },
        );
    }
    let mut logged = whole.clone();
    logged[18..20].fill(2);
    for (name, damage) in LOG {
        let pages = [1, p.root, p.children[0], p.children[1], p.overflow, 1];
        let mut wal = wal_of(&logged, &pages);
        damage(&mut wal, &p);
        // What the log holds is lost from the database itself.
        let mut db = logged.clone();
        db[at(p.children[0])..at(p.children[0]) + PS].fill(0);
        add(
            name,
            LOG_SCRIPTS,
            Files {
                db,
                wal: Some(wal),
                journal: None,
            },
        );
    }
    let pages = [1, p.root, p.children[0], p.pages, p.pages - 1, 1];
    for (name, end) in [
        ("log supplies the last pages", at(p.pages - 1)),
        ("log and database lack a page", at(p.pages - 2)),
        ("database cut inside a page of the log", at(p.pages) + 9),
        ("log beside an empty database", 0),
    ] {
        let wal = Some(wal_of(&logged, &pages));
        add(
            name,
            LOG_SCRIPTS,
            Files {
                db: logged[..end].to_vec(),
                wal,
                journal: None,
            },
        );
    }
    let repeated = wal_of(&logged, &[1, p.root, p.root, p.root, p.root, 1]);
    let short = logged[..at(p.pages - 2)].to_vec();
    let before = Files {
        db: short,
        wal: Some(repeated),
        journal: None,
    };
    add(
        "log with fewer pages than the database lacks",
        LOG_SCRIPTS,
        before,
    );
    for mode in [1, 2] {
        let (whole, p) = auto_vacuum(dir, mode);
        for (name, damage) in POINTER_MAP {
            let mut db = whole.clone();
            damage(&mut db, &p);
            let name = format!("auto_vacuum={mode}, {name}");
            add(
                &name,
                SCRIPTS,
                Files {
                    db,
                    ..Files::default()
                },
            );
        }
    }
    for (name, damage) in JOURNAL {
        let mut journal = journal_of(&whole, &[1, p.root, p.children[0], p.children[1]]);
        damage(&mut journal, &p);
        let mut db = whole.clone();
        db[at(p.children[0])..at(p.children[0]) + PS].fill(0);
        add(
            name,
            JOURNAL_SCRIPTS,
            Files {
                db,
                wal: None,
                journal: Some(journal),
            },
        );
    }
    all
}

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

/// Damage at a random place, with pages of every size that has limits of its own. In pages
/// of 65536 bytes, offsets no longer fit in 16 bits.
fn swept_case(whole: &[Vec<u8>], seed: u64, i: usize) -> Case {
    let mut r = Rng(seed.wrapping_mul(1 << 32).wrapping_add(i as u64));
    let mut db = r.pick(&[0usize, 1, 1, 2, 2, 2]);
    let ps = [1024, 4096, 65_536][db];
    let sql = r.pick(SCRIPTS);
    let mut d = whole[db].clone();
    db = d.len() / ps;
    for _ in 0..r.pick(&[1, 1, 2, 4]) {
        let p = r.below(db);
        let h = p * ps + if p == 0 { 100 } else { 0 };
        let any = r.below(ps);
        let v16 = r.pick(&[0, 1, 4, 8, ps / 2, ps - 1, ps - 3, 0xffff, any]);
        let v32 = r.pick(&[0, 1, 2, db, db + 1, p + 1, 0x7fff_ffff, 0xffff_ffff]) as u32;
        let count = be16(&d, h + 3).min((ps - 120) / 2);
        let array = h + if matches!(d[h], 2 | 5) { 12 } else { 8 };
        let slot = array + 2 * r.below(count);
        match r.below(9) {
            0 => d[p * ps + any] ^= 1 << r.below(8),
            1 | 2 => put16(&mut d, h + r.pick(&[1, 3, 5]), v16),
            3 => d[h + 7] = r.next() as u8,
            4 => put16(&mut d, slot, v16),
            5 => put32(&mut d, h + 8, v32),
            6 | 7 => {
                let c = (p * ps + be16(&d, slot)).min(d.len() - 12) + r.below(9);
                d[c] = r.pick(&[0, 1, 0x7f, 0x80, 0xff]);
            }
            _ => put32(&mut d, r.pick(&[28, 32, 36, 52]), v32),
        }
    }
    Case {
        name: format!("sweep {i}, {ps}"),
        before: Files {
            db: d,
            ..Files::default()
        },
        sql,
    }
}

fn sweep_cases(dir: &Scratch, count: usize) -> Vec<Case> {
    let whole = [1024, 4096, 65_536].map(|ps| fixture(dir, ps, 40_000));
    let seed = std::env::var("CORRUPT_SEED").map_or(1, |v| v.parse().expect("a number"));
    (0..count).map(|i| swept_case(&whole, seed, i)).collect()
}

/// Compares every case with Blood, or prints what Blood does.
fn against_blood(dir: &Scratch, program: &str, cases: &[Case]) {
    let print = std::env::var_os("CORRUPT_PRINT").is_some();
    let db = dir.path("blood.db");
    let (mut errors, mut wrong) = (0, Vec::new());
    for c in cases {
        c.before.write(&db);
        let want = run_blood(program, &db, c.sql);
        let left = Files::read(&db);
        errors += usize::from(want.0 != "ok");
        if print {
            println!(
                "TABLE    (\"{}\", \"{}\", {}),",
                c.name,
                want.0,
                digest(&want, &left)
            );
        }
        let (r, after) = limited(dir, &c.name, &c.before, c.sql);
        if r != want || after != left {
            let part = if r == want { "files" } else { "result" };
            wrong.push(format!(
                "{}: {part}: Blood {:?}, here {:?}",
                c.name, want.0, r.0
            ));
        }
    }
    println!(
        "{} cases, {errors} errors in Blood, {} differ",
        cases.len(),
        wrong.len()
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn compare(dir: &Scratch, cases: &[Case], golden: &[(&str, &str, u32)]) {
    if let Ok(program) = std::env::var("BSQLITE") {
        return against_blood(dir, &program, cases);
    }
    assert_eq!(cases.len(), golden.len(), "one expectation for each case");
    let mut wrong = Vec::new();
    for (c, (name, status, hash)) in cases.iter().zip(golden) {
        assert_eq!(c.name, *name);
        let (r, after) = limited(dir, &c.name, &c.before, c.sql);
        if r.0 != *status {
            wrong.push(format!("{name}: {:?} instead of {status:?}", r.0));
        } else if digest(&r, &after) != *hash {
            let out = String::from_utf8_lossy(&r.1[..r.1.len().min(200)]).into_owned();
            wrong.push(format!(
                "{name}: {status}, but with other output or files: {out:?}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ from Blood:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn named_damage_gives_what_blood_gives() {
    let dir = Scratch::new("named");
    let cases = named_cases(&dir);
    compare(&dir, &cases, NAMED);
}

#[test]
fn damage_in_pages_of_other_sizes_gives_what_blood_gives() {
    let dir = Scratch::new("sweep");
    let count = std::env::var("CORRUPT_CASES").map_or(300, |v| v.parse().expect("a number"));
    let cases = sweep_cases(&dir, count);
    compare(&dir, &cases, SWEEP);
}

/// The name of the case, the status, and a hash of the status, the output and the files.
#[rustfmt::skip]
const NAMED: &[(&str, &str, u32)] = &[
    ("intact / 0", "ok", 768770752),
    ("intact / 1", "ok", 372492916),
    ("intact / 2", "ok", 1708655513),
    ("intact / 3", "ok", 2318457237),
    ("intact / 4", "ok", 2173006077),
    ("intact / 5", "ok", 807389761),
    ("empty file / 0", "not found", 715233760),
    ("empty file / 1", "not found", 715233760),
    ("empty file / 2", "ok", 3199617957),
    ("empty file / 3", "not found", 715233760),
    ("empty file / 4", "not found", 715233760),
    ("empty file / 5", "ok", 226068846),
    ("one byte / 0", "unexpected end of file", 2413347416),
    ("one byte / 1", "unexpected end of file", 2413347416),
    ("one byte / 2", "unexpected end of file", 2413347416),
    ("one byte / 3", "unexpected end of file", 2413347416),
    ("one byte / 4", "unexpected end of file", 2413347416),
    ("one byte / 5", "unexpected end of file", 2413347416),
    ("half a header / 0", "unexpected end of file", 3532661430),
    ("half a header / 1", "unexpected end of file", 3532661430),
    ("half a header / 2", "unexpected end of file", 3532661430),
    ("half a header / 3", "unexpected end of file", 3532661430),
    ("half a header / 4", "unexpected end of file", 3532661430),
    ("half a header / 5", "unexpected end of file", 3532661430),
    ("header only / 0", "unexpected end of file", 3491461250),
    ("header only / 1", "unexpected end of file", 3491461250),
    ("header only / 2", "unexpected end of file", 3491461250),
    ("header only / 3", "unexpected end of file", 3491461250),
    ("header only / 4", "unexpected end of file", 3491461250),
    ("header only / 5", "unexpected end of file", 3491461250),
    ("one page less a byte / 0", "unexpected end of file", 683682966),
    ("one page less a byte / 1", "unexpected end of file", 683682966),
    ("one page less a byte / 2", "unexpected end of file", 683682966),
    ("one page less a byte / 3", "unexpected end of file", 683682966),
    ("one page less a byte / 4", "unexpected end of file", 683682966),
    ("one page less a byte / 5", "unexpected end of file", 683682966),
    ("first page only / 0", "unexpected end of file", 3264855183),
    ("first page only / 1", "unexpected end of file", 3264855183),
    ("first page only / 2", "unexpected end of file", 3264855183),
    ("first page only / 3", "unexpected end of file", 3264855183),
    ("first page only / 4", "unexpected end of file", 3264855183),
    ("first page only / 5", "unexpected end of file", 3264855183),
    ("cut inside page two / 0", "unexpected end of file", 474554668),
    ("cut inside page two / 1", "unexpected end of file", 474554668),
    ("cut inside page two / 2", "unexpected end of file", 474554668),
    ("cut inside page two / 3", "unexpected end of file", 474554668),
    ("cut inside page two / 4", "unexpected end of file", 474554668),
    ("cut inside page two / 5", "unexpected end of file", 474554668),
    ("last byte missing / 0", "unexpected end of file", 1900313769),
    ("last byte missing / 1", "unexpected end of file", 1900313769),
    ("last byte missing / 2", "unexpected end of file", 1900313769),
    ("last byte missing / 3", "unexpected end of file", 1900313769),
    ("last byte missing / 4", "unexpected end of file", 1900313769),
    ("last byte missing / 5", "unexpected end of file", 1900313769),
    ("last page missing / 0", "unexpected end of file", 1515668482),
    ("last page missing / 1", "unexpected end of file", 1515668482),
    ("last page missing / 2", "unexpected end of file", 1515668482),
    ("last page missing / 3", "unexpected end of file", 1515668482),
    ("last page missing / 4", "unexpected end of file", 1515668482),
    ("last page missing / 5", "unexpected end of file", 1515668482),
    ("half of the pages missing / 0", "unexpected end of file", 3927897689),
    ("half of the pages missing / 1", "unexpected end of file", 3927897689),
    ("half of the pages missing / 2", "unexpected end of file", 3927897689),
    ("half of the pages missing / 3", "unexpected end of file", 3927897689),
    ("half of the pages missing / 4", "unexpected end of file", 3927897689),
    ("half of the pages missing / 5", "unexpected end of file", 3927897689),
    ("a page too many / 0", "ok", 2865431458),
    ("a page too many / 1", "ok", 2989265138),
    ("a page too many / 2", "ok", 2824281543),
    ("a page too many / 3", "ok", 2318457237),
    ("a page too many / 4", "ok", 2173006077),
    ("a page too many / 5", "ok", 807389761),
    ("page size 0 / 0", "not a SQLite 3 database", 2461785610),
    ("page size 0 / 1", "not a SQLite 3 database", 2461785610),
    ("page size 0 / 2", "not a SQLite 3 database", 2461785610),
    ("page size 0 / 3", "not a SQLite 3 database", 2461785610),
    ("page size 0 / 4", "not a SQLite 3 database", 2461785610),
    ("page size 0 / 5", "not a SQLite 3 database", 2461785610),
    ("page size 1, which means 65536 / 0", "unexpected end of file", 319251638),
    ("page size 1, which means 65536 / 1", "unexpected end of file", 319251638),
    ("page size 1, which means 65536 / 2", "unexpected end of file", 319251638),
    ("page size 1, which means 65536 / 3", "unexpected end of file", 319251638),
    ("page size 1, which means 65536 / 4", "unexpected end of file", 319251638),
    ("page size 1, which means 65536 / 5", "unexpected end of file", 319251638),
    ("page size 513 / 0", "not a SQLite 3 database", 890105764),
    ("page size 513 / 1", "not a SQLite 3 database", 890105764),
    ("page size 513 / 2", "not a SQLite 3 database", 890105764),
    ("page size 513 / 3", "not a SQLite 3 database", 890105764),
    ("page size 513 / 4", "not a SQLite 3 database", 890105764),
    ("page size 513 / 5", "not a SQLite 3 database", 890105764),
    ("page size 256 / 0", "not a SQLite 3 database", 22020411),
    ("page size 256 / 1", "not a SQLite 3 database", 22020411),
    ("page size 256 / 2", "not a SQLite 3 database", 22020411),
    ("page size 256 / 3", "not a SQLite 3 database", 22020411),
    ("page size 256 / 4", "not a SQLite 3 database", 22020411),
    ("page size 256 / 5", "not a SQLite 3 database", 22020411),
    ("page size 1024 / 0", "unexpected end of file", 1885932143),
    ("page size 1024 / 1", "unexpected end of file", 1885932143),
    ("page size 1024 / 2", "unexpected end of file", 1885932143),
    ("page size 1024 / 3", "unexpected end of file", 1885932143),
    ("page size 1024 / 4", "unexpected end of file", 1885932143),
    ("page size 1024 / 5", "unexpected end of file", 1885932143),
    ("32 reserved bytes / 0", "corrupt page, cell, or record", 3696899198),
    ("32 reserved bytes / 1", "corrupt page, cell, or record", 3696899198),
    ("32 reserved bytes / 2", "corrupt page, cell, or record", 3696899198),
    ("32 reserved bytes / 3", "corrupt page, cell, or record", 3696899198),
    ("32 reserved bytes / 4", "corrupt page, cell, or record", 3696899198),
    ("32 reserved bytes / 5", "corrupt page, cell, or record", 3696899198),
    ("33 reserved bytes / 0", "not a SQLite 3 database", 2603015729),
    ("33 reserved bytes / 1", "not a SQLite 3 database", 2603015729),
    ("33 reserved bytes / 2", "not a SQLite 3 database", 2603015729),
    ("33 reserved bytes / 3", "not a SQLite 3 database", 2603015729),
    ("33 reserved bytes / 4", "not a SQLite 3 database", 2603015729),
    ("33 reserved bytes / 5", "not a SQLite 3 database", 2603015729),
    ("255 reserved bytes / 0", "not a SQLite 3 database", 1057979456),
    ("255 reserved bytes / 1", "not a SQLite 3 database", 1057979456),
    ("255 reserved bytes / 2", "not a SQLite 3 database", 1057979456),
    ("255 reserved bytes / 3", "not a SQLite 3 database", 1057979456),
    ("255 reserved bytes / 4", "not a SQLite 3 database", 1057979456),
    ("255 reserved bytes / 5", "not a SQLite 3 database", 1057979456),
    ("page count 0 / 0", "ok", 3760750927),
    ("page count 0 / 1", "ok", 2537251631),
    ("page count 0 / 2", "ok", 1906927326),
    ("page count 0 / 3", "ok", 2318457237),
    ("page count 0 / 4", "ok", 2173006077),
    ("page count 0 / 5", "ok", 807389761),
    ("page count 1 / 0", "corrupt page, cell, or record", 92129722),
    ("page count 1 / 1", "corrupt page, cell, or record", 92129722),
    ("page count 1 / 2", "corrupt page, cell, or record", 92129722),
    ("page count 1 / 3", "corrupt page, cell, or record", 92129722),
    ("page count 1 / 4", "corrupt page, cell, or record", 92129722),
    ("page count 1 / 5", "corrupt page, cell, or record", 92129722),
    ("page count one short / 0", "ok", 2144088681),
    ("page count one short / 1", "ok", 1659792101),
    ("page count one short / 2", "ok", 2800777999),
    ("page count one short / 3", "corrupt page, cell, or record", 3079786986),
    ("page count one short / 4", "corrupt page, cell, or record", 3079786986),
    ("page count one short / 5", "corrupt page, cell, or record", 3079786986),
    ("page count one over / 0", "unexpected end of file", 463613255),
    ("page count one over / 1", "unexpected end of file", 463613255),
    ("page count one over / 2", "unexpected end of file", 463613255),
    ("page count one over / 3", "unexpected end of file", 463613255),
    ("page count one over / 4", "unexpected end of file", 463613255),
    ("page count one over / 5", "unexpected end of file", 463613255),
    ("page count at its limit / 0", "unexpected end of file", 719264425),
    ("page count at its limit / 1", "unexpected end of file", 719264425),
    ("page count at its limit / 2", "unexpected end of file", 719264425),
    ("page count at its limit / 3", "unexpected end of file", 719264425),
    ("page count at its limit / 4", "unexpected end of file", 719264425),
    ("page count at its limit / 5", "unexpected end of file", 719264425),
    ("page count 2^32-1 / 0", "unexpected end of file", 3114541465),
    ("page count 2^32-1 / 1", "unexpected end of file", 3114541465),
    ("page count 2^32-1 / 2", "unexpected end of file", 3114541465),
    ("page count 2^32-1 / 3", "unexpected end of file", 3114541465),
    ("page count 2^32-1 / 4", "unexpected end of file", 3114541465),
    ("page count 2^32-1 / 5", "unexpected end of file", 3114541465),
    ("page count of an old writer / 0", "ok", 4173485853),
    ("page count of an old writer / 1", "ok", 582204776),
    ("page count of an old writer / 2", "ok", 3613391637),
    ("page count of an old writer / 3", "ok", 2318457237),
    ("page count of an old writer / 4", "ok", 2173006077),
    ("page count of an old writer / 5", "ok", 807389761),
    ("change counter 2^32-1 / 0", "ok", 465546908),
    ("change counter 2^32-1 / 1", "ok", 2167162337),
    ("change counter 2^32-1 / 2", "ok", 3170808284),
    ("change counter 2^32-1 / 3", "ok", 2223337519),
    ("change counter 2^32-1 / 4", "ok", 4064642161),
    ("change counter 2^32-1 / 5", "ok", 557291965),
    ("schema cookie 2^32-1 / 0", "ok", 1867118719),
    ("schema cookie 2^32-1 / 1", "ok", 1016377266),
    ("schema cookie 2^32-1 / 2", "ok", 830385157),
    ("schema cookie 2^32-1 / 3", "ok", 3486667647),
    ("schema cookie 2^32-1 / 4", "ok", 2836100212),
    ("schema cookie 2^32-1 / 5", "ok", 240345485),
    ("auto-vacuum with no pointer map / 0", "ok", 3396119906),
    ("auto-vacuum with no pointer map / 1", "ok", 1434468107),
    ("auto-vacuum with no pointer map / 2", "ok", 2169827772),
    ("auto-vacuum with no pointer map / 3", "unsupported SQLite feature", 1192289223),
    ("auto-vacuum with no pointer map / 4", "unsupported SQLite feature", 1192289223),
    ("auto-vacuum with no pointer map / 5", "unsupported SQLite feature", 1192289223),
    ("freelist trunk is page 1 / 0", "ok", 2001834712),
    ("freelist trunk is page 1 / 1", "ok", 3577743687),
    ("freelist trunk is page 1 / 2", "ok", 2389996101),
    ("freelist trunk is page 1 / 3", "corrupt page, cell, or record", 2575246633),
    ("freelist trunk is page 1 / 4", "corrupt page, cell, or record", 2575246633),
    ("freelist trunk is page 1 / 5", "corrupt page, cell, or record", 2575246633),
    ("freelist trunk past the end / 0", "ok", 3119299972),
    ("freelist trunk past the end / 1", "ok", 2511889664),
    ("freelist trunk past the end / 2", "ok", 1949670661),
    ("freelist trunk past the end / 3", "corrupt page, cell, or record", 4061569516),
    ("freelist trunk past the end / 4", "corrupt page, cell, or record", 4061569516),
    ("freelist trunk past the end / 5", "corrupt page, cell, or record", 4061569516),
    ("freelist trunk 2^32-1 / 0", "ok", 3819259426),
    ("freelist trunk 2^32-1 / 1", "ok", 2489745222),
    ("freelist trunk 2^32-1 / 2", "ok", 4079005173),
    ("freelist trunk 2^32-1 / 3", "corrupt page, cell, or record", 3742955276),
    ("freelist trunk 2^32-1 / 4", "corrupt page, cell, or record", 3742955276),
    ("freelist trunk 2^32-1 / 5", "corrupt page, cell, or record", 3742955276),
    ("freelist trunk is a table / 0", "ok", 2347839939),
    ("freelist trunk is a table / 1", "ok", 112158248),
    ("freelist trunk is a table / 2", "ok", 2768460699),
    ("freelist trunk is a table / 3", "corrupt page, cell, or record", 420706366),
    ("freelist trunk is a table / 4", "corrupt page, cell, or record", 420706366),
    ("freelist trunk is a table / 5", "corrupt page, cell, or record", 420706366),
    ("freelist trunk 0 with a count / 0", "ok", 2211985467),
    ("freelist trunk 0 with a count / 1", "ok", 2472642938),
    ("freelist trunk 0 with a count / 2", "ok", 2254354105),
    ("freelist trunk 0 with a count / 3", "corrupt page, cell, or record", 3345901143),
    ("freelist trunk 0 with a count / 4", "corrupt page, cell, or record", 3345901143),
    ("freelist trunk 0 with a count / 5", "corrupt page, cell, or record", 3345901143),
    ("freelist count 0 with a trunk / 0", "ok", 1849853355),
    ("freelist count 0 with a trunk / 1", "ok", 777626893),
    ("freelist count 0 with a trunk / 2", "ok", 1808030268),
    ("freelist count 0 with a trunk / 3", "corrupt page, cell, or record", 1611910228),
    ("freelist count 0 with a trunk / 4", "corrupt page, cell, or record", 1611910228),
    ("freelist count 0 with a trunk / 5", "corrupt page, cell, or record", 1611910228),
    ("freelist count one over / 0", "ok", 2311576692),
    ("freelist count one over / 1", "ok", 2728051517),
    ("freelist count one over / 2", "ok", 2000893959),
    ("freelist count one over / 3", "corrupt page, cell, or record", 72815879),
    ("freelist count one over / 4", "corrupt page, cell, or record", 72815879),
    ("freelist count one over / 5", "corrupt page, cell, or record", 72815879),
    ("freelist count 1 / 0", "ok", 2612596647),
    ("freelist count 1 / 1", "ok", 3554268241),
    ("freelist count 1 / 2", "ok", 2224046008),
    ("freelist count 1 / 3", "corrupt page, cell, or record", 763208935),
    ("freelist count 1 / 4", "corrupt page, cell, or record", 763208935),
    ("freelist count 1 / 5", "corrupt page, cell, or record", 763208935),
    ("freelist count 2^32-1 / 0", "ok", 2481935883),
    ("freelist count 2^32-1 / 1", "ok", 118204068),
    ("freelist count 2^32-1 / 2", "ok", 1042077075),
    ("freelist count 2^32-1 / 3", "corrupt page, cell, or record", 3052916148),
    ("freelist count 2^32-1 / 4", "corrupt page, cell, or record", 3052916148),
    ("freelist count 2^32-1 / 5", "corrupt page, cell, or record", 3052916148),
    ("trunk links to itself / 0", "ok", 2477270362),
    ("trunk links to itself / 1", "ok", 1389303398),
    ("trunk links to itself / 2", "ok", 1180361965),
    ("trunk links to itself / 3", "corrupt page, cell, or record", 1575031037),
    ("trunk links to itself / 4", "corrupt page, cell, or record", 1575031037),
    ("trunk links to itself / 5", "corrupt page, cell, or record", 1575031037),
    ("trunk links past the end / 0", "ok", 527367367),
    ("trunk links past the end / 1", "ok", 2300101034),
    ("trunk links past the end / 2", "ok", 3623496141),
    ("trunk links past the end / 3", "corrupt page, cell, or record", 2680026607),
    ("trunk links past the end / 4", "corrupt page, cell, or record", 2680026607),
    ("trunk links past the end / 5", "corrupt page, cell, or record", 2680026607),
    ("trunk links to page 1 / 0", "ok", 615097175),
    ("trunk links to page 1 / 1", "ok", 3189188218),
    ("trunk links to page 1 / 2", "ok", 2104593056),
    ("trunk links to page 1 / 3", "corrupt page, cell, or record", 1785777118),
    ("trunk links to page 1 / 4", "corrupt page, cell, or record", 1785777118),
    ("trunk links to page 1 / 5", "corrupt page, cell, or record", 1785777118),
    ("trunk with 0 leaves / 0", "ok", 1111235166),
    ("trunk with 0 leaves / 1", "ok", 1933907159),
    ("trunk with 0 leaves / 2", "ok", 3640379219),
    ("trunk with 0 leaves / 3", "corrupt page, cell, or record", 3496097044),
    ("trunk with 0 leaves / 4", "corrupt page, cell, or record", 3496097044),
    ("trunk with 0 leaves / 5", "corrupt page, cell, or record", 3496097044),
    ("trunk one leaf over its page / 0", "ok", 3733363691),
    ("trunk one leaf over its page / 1", "ok", 2081129509),
    ("trunk one leaf over its page / 2", "ok", 2481487504),
    ("trunk one leaf over its page / 3", "corrupt page, cell, or record", 3291966418),
    ("trunk one leaf over its page / 4", "corrupt page, cell, or record", 3291966418),
    ("trunk one leaf over its page / 5", "corrupt page, cell, or record", 3291966418),
    ("trunk with 2^32-1 leaves / 0", "ok", 2966860763),
    ("trunk with 2^32-1 leaves / 1", "ok", 1048436465),
    ("trunk with 2^32-1 leaves / 2", "ok", 1427801324),
    ("trunk with 2^32-1 leaves / 3", "corrupt page, cell, or record", 2315974456),
    ("trunk with 2^32-1 leaves / 4", "corrupt page, cell, or record", 2315974456),
    ("trunk with 2^32-1 leaves / 5", "corrupt page, cell, or record", 2315974456),
    ("trunk with 2^30 leaves / 0", "ok", 2149062794),
    ("trunk with 2^30 leaves / 1", "ok", 3468015530),
    ("trunk with 2^30 leaves / 2", "ok", 2557670933),
    ("trunk with 2^30 leaves / 3", "corrupt page, cell, or record", 1263518708),
    ("trunk with 2^30 leaves / 4", "corrupt page, cell, or record", 1263518708),
    ("trunk with 2^30 leaves / 5", "corrupt page, cell, or record", 1263518708),
    ("every free leaf is 0 / 0", "ok", 2315269876),
    ("every free leaf is 0 / 1", "ok", 4086765964),
    ("every free leaf is 0 / 2", "ok", 3652252862),
    ("every free leaf is 0 / 3", "corrupt page, cell, or record", 2233440356),
    ("every free leaf is 0 / 4", "corrupt page, cell, or record", 2233440356),
    ("every free leaf is 0 / 5", "corrupt page, cell, or record", 2233440356),
    ("every free leaf is 2^32-1 / 0", "ok", 637535829),
    ("every free leaf is 2^32-1 / 1", "ok", 3747147916),
    ("every free leaf is 2^32-1 / 2", "ok", 3411415126),
    ("every free leaf is 2^32-1 / 3", "corrupt page, cell, or record", 2413086376),
    ("every free leaf is 2^32-1 / 4", "corrupt page, cell, or record", 2413086376),
    ("every free leaf is 2^32-1 / 5", "corrupt page, cell, or record", 2413086376),
    ("free leaves are the trunk / 0", "ok", 1899555988),
    ("free leaves are the trunk / 1", "ok", 1598274352),
    ("free leaves are the trunk / 2", "ok", 4274966184),
    ("free leaves are the trunk / 3", "corrupt page, cell, or record", 2573382432),
    ("free leaves are the trunk / 4", "corrupt page, cell, or record", 2573382432),
    ("free leaves are the trunk / 5", "corrupt page, cell, or record", 2573382432),
    ("free leaves are a table / 0", "ok", 2467828990),
    ("free leaves are a table / 1", "ok", 3530177041),
    ("free leaves are a table / 2", "ok", 425704165),
    ("free leaves are a table / 3", "corrupt page, cell, or record", 18079933),
    ("free leaves are a table / 4", "corrupt page, cell, or record", 18079933),
    ("free leaves are a table / 5", "corrupt page, cell, or record", 18079933),
    ("root is its own first child / 0", "corrupt page, cell, or record", 2298261240),
    ("root is its own first child / 1", "corrupt page, cell, or record", 2298261240),
    ("root is its own first child / 2", "ok", 2291033158),
    ("root is its own first child / 3", "corrupt page, cell, or record", 2298261240),
    ("root is its own first child / 4", "corrupt page, cell, or record", 2298261240),
    ("root is its own first child / 5", "corrupt page, cell, or record", 2298261240),
    ("root is its own last child / 0", "corrupt page, cell, or record", 3052356562),
    ("root is its own last child / 1", "corrupt page, cell, or record", 3052356562),
    ("root is its own last child / 2", "ok", 3009643300),
    ("root is its own last child / 3", "corrupt page, cell, or record", 3052356562),
    ("root is its own last child / 4", "corrupt page, cell, or record", 3052356562),
    ("root is its own last child / 5", "corrupt page, cell, or record", 3052356562),
    ("a child is a copy of the root / 0", "corrupt page, cell, or record", 4254210124),
    ("a child is a copy of the root / 1", "corrupt page, cell, or record", 4254210124),
    ("a child is a copy of the root / 2", "ok", 967168575),
    ("a child is a copy of the root / 3", "corrupt page, cell, or record", 4254210124),
    ("a child is a copy of the root / 4", "corrupt page, cell, or record", 4254210124),
    ("a child is a copy of the root / 5", "corrupt page, cell, or record", 4254210124),
    ("two children are one page / 0", "corrupt page, cell, or record", 2684619309),
    ("two children are one page / 1", "ok", 3956496834),
    ("two children are one page / 2", "ok", 1008660864),
    ("two children are one page / 3", "corrupt page, cell, or record", 2684619309),
    ("two children are one page / 4", "corrupt page, cell, or record", 2684619309),
    ("two children are one page / 5", "corrupt page, cell, or record", 2684619309),
    ("child 0 / 0", "corrupt page, cell, or record", 1128539110),
    ("child 0 / 1", "corrupt page, cell, or record", 1128539110),
    ("child 0 / 2", "ok", 3559807130),
    ("child 0 / 3", "corrupt page, cell, or record", 1128539110),
    ("child 0 / 4", "corrupt page, cell, or record", 1128539110),
    ("child 0 / 5", "corrupt page, cell, or record", 1128539110),
    ("child is page 1 / 0", "corrupt page, cell, or record", 1149423934),
    ("child is page 1 / 1", "corrupt page, cell, or record", 1149423934),
    ("child is page 1 / 2", "ok", 2041760585),
    ("child is page 1 / 3", "corrupt page, cell, or record", 1149423934),
    ("child is page 1 / 4", "corrupt page, cell, or record", 1149423934),
    ("child is page 1 / 5", "corrupt page, cell, or record", 1149423934),
    ("child past the end / 0", "unexpected end of file", 3374566638),
    ("child past the end / 1", "ok", 431885757),
    ("child past the end / 2", "ok", 2445922281),
    ("child past the end / 3", "corrupt page, cell, or record", 1555960119),
    ("child past the end / 4", "corrupt page, cell, or record", 1555960119),
    ("child past the end / 5", "corrupt page, cell, or record", 1555960119),
    ("child 2^32-1 / 0", "unexpected end of file", 749230502),
    ("child 2^32-1 / 1", "corrupt page, cell, or record", 2580661627),
    ("child 2^32-1 / 2", "ok", 1934461523),
    ("child 2^32-1 / 3", "corrupt page, cell, or record", 2580661627),
    ("child 2^32-1 / 4", "corrupt page, cell, or record", 2580661627),
    ("child 2^32-1 / 5", "corrupt page, cell, or record", 2580661627),
    ("child is a free page / 0", "corrupt page, cell, or record", 2447754734),
    ("child is a free page / 1", "ok", 3104159175),
    ("child is a free page / 2", "ok", 4218163657),
    ("child is a free page / 3", "corrupt page, cell, or record", 2447754734),
    ("child is a free page / 4", "corrupt page, cell, or record", 2447754734),
    ("child is a free page / 5", "corrupt page, cell, or record", 2447754734),
    ("child is an index page / 0", "corrupt page, cell, or record", 2983788957),
    ("child is an index page / 1", "ok", 1871786738),
    ("child is an index page / 2", "ok", 2325892284),
    ("child is an index page / 3", "corrupt page, cell, or record", 2983788957),
    ("child is an index page / 4", "corrupt page, cell, or record", 2983788957),
    ("child is an index page / 5", "corrupt page, cell, or record", 2983788957),
    ("last child 0 / 0", "corrupt page, cell, or record", 3975170362),
    ("last child 0 / 1", "corrupt page, cell, or record", 3975170362),
    ("last child 0 / 2", "ok", 3216646898),
    ("last child 0 / 3", "corrupt page, cell, or record", 3975170362),
    ("last child 0 / 4", "corrupt page, cell, or record", 3975170362),
    ("last child 0 / 5", "corrupt page, cell, or record", 3975170362),
    ("last child 2^32-1 / 0", "unexpected end of file", 1974691586),
    ("last child 2^32-1 / 1", "corrupt page, cell, or record", 280437909),
    ("last child 2^32-1 / 2", "ok", 98596375),
    ("last child 2^32-1 / 3", "corrupt page, cell, or record", 280437909),
    ("last child 2^32-1 / 4", "corrupt page, cell, or record", 280437909),
    ("last child 2^32-1 / 5", "corrupt page, cell, or record", 280437909),
    ("dividers out of order / 0", "ok", 983015290),
    ("dividers out of order / 1", "corrupt page, cell, or record", 4060516928),
    ("dividers out of order / 2", "ok", 2516748573),
    ("dividers out of order / 3", "corrupt page, cell, or record", 4060516928),
    ("dividers out of order / 4", "corrupt page, cell, or record", 4060516928),
    ("dividers out of order / 5", "corrupt page, cell, or record", 4060516928),
    ("root with no cells / 0", "ok", 2571573526),
    ("root with no cells / 1", "corrupt page, cell, or record", 807036895),
    ("root with no cells / 2", "ok", 1555024919),
    ("root with no cells / 3", "corrupt page, cell, or record", 807036895),
    ("root with no cells / 4", "corrupt page, cell, or record", 807036895),
    ("root with no cells / 5", "corrupt page, cell, or record", 807036895),
    ("root with 65535 cells / 0", "corrupt page, cell, or record", 300189383),
    ("root with 65535 cells / 1", "corrupt page, cell, or record", 300189383),
    ("root with 65535 cells / 2", "ok", 3488690181),
    ("root with 65535 cells / 3", "corrupt page, cell, or record", 300189383),
    ("root with 65535 cells / 4", "corrupt page, cell, or record", 300189383),
    ("root with 65535 cells / 5", "corrupt page, cell, or record", 300189383),
    ("root of no known kind / 0", "corrupt page, cell, or record", 1967627944),
    ("root of no known kind / 1", "corrupt page, cell, or record", 1967627944),
    ("root of no known kind / 2", "ok", 3910775549),
    ("root of no known kind / 3", "corrupt page, cell, or record", 1967627944),
    ("root of no known kind / 4", "corrupt page, cell, or record", 1967627944),
    ("root of no known kind / 5", "corrupt page, cell, or record", 1967627944),
    ("leaf with no cells / 0", "ok", 3809966760),
    ("leaf with no cells / 1", "corrupt page, cell, or record", 1874023507),
    ("leaf with no cells / 2", "ok", 1501218454),
    ("leaf with no cells / 3", "corrupt page, cell, or record", 1874023507),
    ("leaf with no cells / 4", "corrupt page, cell, or record", 1874023507),
    ("leaf with no cells / 5", "corrupt page, cell, or record", 1874023507),
    ("leaf one cell over / 0", "corrupt page, cell, or record", 4271822601),
    ("leaf one cell over / 1", "corrupt page, cell, or record", 4271822601),
    ("leaf one cell over / 2", "ok", 4070017061),
    ("leaf one cell over / 3", "corrupt page, cell, or record", 4271822601),
    ("leaf one cell over / 4", "corrupt page, cell, or record", 4271822601),
    ("leaf one cell over / 5", "corrupt page, cell, or record", 4271822601),
    ("leaf with 65535 cells / 0", "corrupt page, cell, or record", 1463123124),
    ("leaf with 65535 cells / 1", "corrupt page, cell, or record", 1463123124),
    ("leaf with 65535 cells / 2", "ok", 1353591822),
    ("leaf with 65535 cells / 3", "corrupt page, cell, or record", 1463123124),
    ("leaf with 65535 cells / 4", "corrupt page, cell, or record", 1463123124),
    ("leaf with 65535 cells / 5", "corrupt page, cell, or record", 1463123124),
    ("cells start at 0 / 0", "corrupt page, cell, or record", 3025773672),
    ("cells start at 0 / 1", "corrupt page, cell, or record", 3025773672),
    ("cells start at 0 / 2", "ok", 3971300024),
    ("cells start at 0 / 3", "corrupt page, cell, or record", 3025773672),
    ("cells start at 0 / 4", "corrupt page, cell, or record", 3025773672),
    ("cells start at 0 / 5", "corrupt page, cell, or record", 3025773672),
    ("cells start inside the header / 0", "corrupt page, cell, or record", 3943738582),
    ("cells start inside the header / 1", "corrupt page, cell, or record", 3943738582),
    ("cells start inside the header / 2", "ok", 450955520),
    ("cells start inside the header / 3", "corrupt page, cell, or record", 3943738582),
    ("cells start inside the header / 4", "corrupt page, cell, or record", 3943738582),
    ("cells start inside the header / 5", "corrupt page, cell, or record", 3943738582),
    ("cells start at the page end / 0", "corrupt page, cell, or record", 1286202244),
    ("cells start at the page end / 1", "corrupt page, cell, or record", 1286202244),
    ("cells start at the page end / 2", "ok", 3716998967),
    ("cells start at the page end / 3", "corrupt page, cell, or record", 1286202244),
    ("cells start at the page end / 4", "corrupt page, cell, or record", 1286202244),
    ("cells start at the page end / 5", "corrupt page, cell, or record", 1286202244),
    ("cells start past the page / 0", "corrupt page, cell, or record", 652057014),
    ("cells start past the page / 1", "corrupt page, cell, or record", 652057014),
    ("cells start past the page / 2", "ok", 2638601114),
    ("cells start past the page / 3", "corrupt page, cell, or record", 652057014),
    ("cells start past the page / 4", "corrupt page, cell, or record", 652057014),
    ("cells start past the page / 5", "corrupt page, cell, or record", 652057014),
    ("cell pointer 0 / 0", "corrupt page, cell, or record", 901861359),
    ("cell pointer 0 / 1", "corrupt page, cell, or record", 901861359),
    ("cell pointer 0 / 2", "ok", 2468727375),
    ("cell pointer 0 / 3", "corrupt page, cell, or record", 901861359),
    ("cell pointer 0 / 4", "corrupt page, cell, or record", 901861359),
    ("cell pointer 0 / 5", "corrupt page, cell, or record", 901861359),
    ("cell pointer into the header / 0", "corrupt page, cell, or record", 1950677582),
    ("cell pointer into the header / 1", "corrupt page, cell, or record", 1950677582),
    ("cell pointer into the header / 2", "ok", 870509597),
    ("cell pointer into the header / 3", "corrupt page, cell, or record", 1950677582),
    ("cell pointer into the header / 4", "corrupt page, cell, or record", 1950677582),
    ("cell pointer into the header / 5", "corrupt page, cell, or record", 1950677582),
    ("cell pointer at the last byte / 0", "unexpected end of file", 2300374250),
    ("cell pointer at the last byte / 1", "corrupt page, cell, or record", 239182),
    ("cell pointer at the last byte / 2", "ok", 2899164981),
    ("cell pointer at the last byte / 3", "corrupt page, cell, or record", 239182),
    ("cell pointer at the last byte / 4", "corrupt page, cell, or record", 239182),
    ("cell pointer at the last byte / 5", "corrupt page, cell, or record", 239182),
    ("cell pointer three from the end / 0", "corrupt page, cell, or record", 692880750),
    ("cell pointer three from the end / 1", "corrupt page, cell, or record", 692880750),
    ("cell pointer three from the end / 2", "ok", 3134063883),
    ("cell pointer three from the end / 3", "corrupt page, cell, or record", 692880750),
    ("cell pointer three from the end / 4", "corrupt page, cell, or record", 692880750),
    ("cell pointer three from the end / 5", "corrupt page, cell, or record", 692880750),
    ("cell pointer 65535 / 0", "corrupt page, cell, or record", 2968533031),
    ("cell pointer 65535 / 1", "corrupt page, cell, or record", 2968533031),
    ("cell pointer 65535 / 2", "ok", 87175793),
    ("cell pointer 65535 / 3", "corrupt page, cell, or record", 2968533031),
    ("cell pointer 65535 / 4", "corrupt page, cell, or record", 2968533031),
    ("cell pointer 65535 / 5", "corrupt page, cell, or record", 2968533031),
    ("two pointers to one cell / 0", "corrupt page, cell, or record", 2158386660),
    ("two pointers to one cell / 1", "corrupt page, cell, or record", 2158386660),
    ("two pointers to one cell / 2", "ok", 3560322076),
    ("two pointers to one cell / 3", "corrupt page, cell, or record", 2158386660),
    ("two pointers to one cell / 4", "corrupt page, cell, or record", 2158386660),
    ("two pointers to one cell / 5", "corrupt page, cell, or record", 2158386660),
    ("cells out of order / 0", "corrupt page, cell, or record", 2229407698),
    ("cells out of order / 1", "corrupt page, cell, or record", 2229407698),
    ("cells out of order / 2", "ok", 2324360125),
    ("cells out of order / 3", "corrupt page, cell, or record", 2229407698),
    ("cells out of order / 4", "corrupt page, cell, or record", 2229407698),
    ("cells out of order / 5", "corrupt page, cell, or record", 2229407698),
    ("free block is itself / 0", "corrupt page, cell, or record", 1871246114),
    ("free block is itself / 1", "corrupt page, cell, or record", 1871246114),
    ("free block is itself / 2", "ok", 1004333451),
    ("free block is itself / 3", "corrupt page, cell, or record", 1871246114),
    ("free block is itself / 4", "corrupt page, cell, or record", 1871246114),
    ("free block is itself / 5", "corrupt page, cell, or record", 1871246114),
    ("free block before the cells / 0", "corrupt page, cell, or record", 1715088692),
    ("free block before the cells / 1", "corrupt page, cell, or record", 1715088692),
    ("free block before the cells / 2", "ok", 3989475303),
    ("free block before the cells / 3", "corrupt page, cell, or record", 1715088692),
    ("free block before the cells / 4", "corrupt page, cell, or record", 1715088692),
    ("free block before the cells / 5", "corrupt page, cell, or record", 1715088692),
    ("free block at the page end / 0", "corrupt page, cell, or record", 2493573941),
    ("free block at the page end / 1", "corrupt page, cell, or record", 2493573941),
    ("free block at the page end / 2", "ok", 138119388),
    ("free block at the page end / 3", "corrupt page, cell, or record", 2493573941),
    ("free block at the page end / 4", "corrupt page, cell, or record", 2493573941),
    ("free block at the page end / 5", "corrupt page, cell, or record", 2493573941),
    ("free block of 65535 bytes / 0", "corrupt page, cell, or record", 1501900073),
    ("free block of 65535 bytes / 1", "corrupt page, cell, or record", 1501900073),
    ("free block of 65535 bytes / 2", "ok", 3890311733),
    ("free block of 65535 bytes / 3", "corrupt page, cell, or record", 1501900073),
    ("free block of 65535 bytes / 4", "corrupt page, cell, or record", 1501900073),
    ("free block of 65535 bytes / 5", "corrupt page, cell, or record", 1501900073),
    ("free block of 0 bytes / 0", "corrupt page, cell, or record", 3903652731),
    ("free block of 0 bytes / 1", "corrupt page, cell, or record", 3903652731),
    ("free block of 0 bytes / 2", "ok", 1429104767),
    ("free block of 0 bytes / 3", "corrupt page, cell, or record", 3903652731),
    ("free block of 0 bytes / 4", "corrupt page, cell, or record", 3903652731),
    ("free block of 0 bytes / 5", "corrupt page, cell, or record", 3903652731),
    ("255 fragment bytes / 0", "corrupt page, cell, or record", 1586111690),
    ("255 fragment bytes / 1", "corrupt page, cell, or record", 1586111690),
    ("255 fragment bytes / 2", "ok", 1297766012),
    ("255 fragment bytes / 3", "corrupt page, cell, or record", 1586111690),
    ("255 fragment bytes / 4", "corrupt page, cell, or record", 1586111690),
    ("255 fragment bytes / 5", "corrupt page, cell, or record", 1586111690),
    ("60 fragment bytes / 0", "ok", 1290543530),
    ("60 fragment bytes / 1", "corrupt page, cell, or record", 2764900454),
    ("60 fragment bytes / 2", "ok", 455142910),
    ("60 fragment bytes / 3", "corrupt page, cell, or record", 2764900454),
    ("60 fragment bytes / 4", "corrupt page, cell, or record", 2764900454),
    ("60 fragment bytes / 5", "corrupt page, cell, or record", 2764900454),
    ("record of 0 bytes / 0", "corrupt page, cell, or record", 551842036),
    ("record of 0 bytes / 1", "corrupt page, cell, or record", 551842036),
    ("record of 0 bytes / 2", "ok", 2155635501),
    ("record of 0 bytes / 3", "corrupt page, cell, or record", 551842036),
    ("record of 0 bytes / 4", "corrupt page, cell, or record", 551842036),
    ("record of 0 bytes / 5", "corrupt page, cell, or record", 551842036),
    ("record of 127 bytes / 0", "corrupt page, cell, or record", 2525876454),
    ("record of 127 bytes / 1", "corrupt page, cell, or record", 2525876454),
    ("record of 127 bytes / 2", "ok", 3440871209),
    ("record of 127 bytes / 3", "corrupt page, cell, or record", 2525876454),
    ("record of 127 bytes / 4", "corrupt page, cell, or record", 2525876454),
    ("record of 127 bytes / 5", "corrupt page, cell, or record", 2525876454),
    ("record of 2^64-1 bytes / 0", "corrupt page, cell, or record", 3969151578),
    ("record of 2^64-1 bytes / 1", "ok", 563177260),
    ("record of 2^64-1 bytes / 2", "ok", 1357260095),
    ("record of 2^64-1 bytes / 3", "corrupt page, cell, or record", 3969151578),
    ("record of 2^64-1 bytes / 4", "corrupt page, cell, or record", 3969151578),
    ("record of 2^64-1 bytes / 5", "corrupt page, cell, or record", 3969151578),
    ("record of 2^31-1 bytes / 0", "corrupt page, cell, or record", 1469670768),
    ("record of 2^31-1 bytes / 1", "ok", 2259849350),
    ("record of 2^31-1 bytes / 2", "ok", 2189702841),
    ("record of 2^31-1 bytes / 3", "corrupt page, cell, or record", 1469670768),
    ("record of 2^31-1 bytes / 4", "corrupt page, cell, or record", 1469670768),
    ("record of 2^31-1 bytes / 5", "corrupt page, cell, or record", 1469670768),
    ("record one page longer / 0", "corrupt page, cell, or record", 2960090447),
    ("record one page longer / 1", "ok", 489767525),
    ("record one page longer / 2", "ok", 2057292951),
    ("record one page longer / 3", "corrupt page, cell, or record", 2960090447),
    ("record one page longer / 4", "corrupt page, cell, or record", 2960090447),
    ("record one page longer / 5", "corrupt page, cell, or record", 2960090447),
    ("record header of 0 bytes / 0", "corrupt page, cell, or record", 2947422784),
    ("record header of 0 bytes / 1", "ok", 1106140855),
    ("record header of 0 bytes / 2", "ok", 341786599),
    ("record header of 0 bytes / 3", "corrupt page, cell, or record", 2947422784),
    ("record header of 0 bytes / 4", "corrupt page, cell, or record", 2947422784),
    ("record header of 0 bytes / 5", "corrupt page, cell, or record", 2947422784),
    ("record header longer than the record / 0", "corrupt page, cell, or record", 1876513359),
    ("record header longer than the record / 1", "ok", 3703965729),
    ("record header longer than the record / 2", "ok", 2136326031),
    ("record header longer than the record / 3", "corrupt page, cell, or record", 1876513359),
    ("record header longer than the record / 4", "corrupt page, cell, or record", 1876513359),
    ("record header longer than the record / 5", "corrupt page, cell, or record", 1876513359),
    ("column longer than the record / 0", "corrupt page, cell, or record", 2730903613),
    ("column longer than the record / 1", "ok", 478638598),
    ("column longer than the record / 2", "ok", 1606279140),
    ("column longer than the record / 3", "corrupt page, cell, or record", 2730903613),
    ("column longer than the record / 4", "corrupt page, cell, or record", 2730903613),
    ("column longer than the record / 5", "corrupt page, cell, or record", 2730903613),
    ("column of a reserved type / 0", "unsupported SQLite feature", 2507872149),
    ("column of a reserved type / 1", "ok", 3385755110),
    ("column of a reserved type / 2", "unsupported SQLite feature", 2507872149),
    ("column of a reserved type / 3", "unsupported SQLite feature", 2507872149),
    ("column of a reserved type / 4", "unsupported SQLite feature", 2507872149),
    ("column of a reserved type / 5", "unsupported SQLite feature", 2507872149),
    ("row number of nine bytes / 0", "corrupt page, cell, or record", 275308287),
    ("row number of nine bytes / 1", "corrupt page, cell, or record", 275308287),
    ("row number of nine bytes / 2", "ok", 1221511367),
    ("row number of nine bytes / 3", "corrupt page, cell, or record", 275308287),
    ("row number of nine bytes / 4", "corrupt page, cell, or record", 275308287),
    ("row number of nine bytes / 5", "corrupt page, cell, or record", 275308287),
    ("overflow page links to itself / 0", "ok", 1891959504),
    ("overflow page links to itself / 1", "ok", 1030920047),
    ("overflow page links to itself / 2", "ok", 2164312886),
    ("overflow page links to itself / 3", "corrupt page, cell, or record", 3388074289),
    ("overflow page links to itself / 4", "corrupt page, cell, or record", 3388074289),
    ("overflow page links to itself / 5", "corrupt page, cell, or record", 3388074289),
    ("overflow page links to its leaf / 0", "ok", 1822149789),
    ("overflow page links to its leaf / 1", "ok", 3710516315),
    ("overflow page links to its leaf / 2", "ok", 851978088),
    ("overflow page links to its leaf / 3", "corrupt page, cell, or record", 2991137435),
    ("overflow page links to its leaf / 4", "corrupt page, cell, or record", 2991137435),
    ("overflow page links to its leaf / 5", "corrupt page, cell, or record", 2991137435),
    ("overflow page links past the end / 0", "ok", 3193058644),
    ("overflow page links past the end / 1", "ok", 1015316754),
    ("overflow page links past the end / 2", "ok", 78666947),
    ("overflow page links past the end / 3", "corrupt page, cell, or record", 1239749994),
    ("overflow page links past the end / 4", "corrupt page, cell, or record", 1239749994),
    ("overflow page links past the end / 5", "corrupt page, cell, or record", 1239749994),
    ("overflow page links to 2^32-1 / 0", "ok", 1903440910),
    ("overflow page links to 2^32-1 / 1", "ok", 3493669425),
    ("overflow page links to 2^32-1 / 2", "ok", 520214635),
    ("overflow page links to 2^32-1 / 3", "corrupt page, cell, or record", 892011333),
    ("overflow page links to 2^32-1 / 4", "corrupt page, cell, or record", 892011333),
    ("overflow page links to 2^32-1 / 5", "corrupt page, cell, or record", 892011333),
    ("overflow chain ends early / 0", "ok", 1272862894),
    ("overflow chain ends early / 1", "ok", 3902400974),
    ("overflow chain ends early / 2", "ok", 106856567),
    ("overflow chain ends early / 3", "corrupt page, cell, or record", 1181392153),
    ("overflow chain ends early / 4", "corrupt page, cell, or record", 1181392153),
    ("overflow chain ends early / 5", "corrupt page, cell, or record", 1181392153),
    ("overflow page links to page 1 / 0", "ok", 1801413303),
    ("overflow page links to page 1 / 1", "ok", 1216189705),
    ("overflow page links to page 1 / 2", "ok", 1243801875),
    ("overflow page links to page 1 / 3", "corrupt page, cell, or record", 2657848133),
    ("overflow page links to page 1 / 4", "corrupt page, cell, or record", 2657848133),
    ("overflow page links to page 1 / 5", "corrupt page, cell, or record", 2657848133),
    ("index root is its own child / 0", "corrupt page, cell, or record", 2612117406),
    ("index root is its own child / 1", "corrupt page, cell, or record", 2612117406),
    ("index root is its own child / 2", "ok", 4164504224),
    ("index root is its own child / 3", "corrupt page, cell, or record", 2612117406),
    ("index root is its own child / 4", "corrupt page, cell, or record", 2612117406),
    ("index root is its own child / 5", "corrupt page, cell, or record", 2612117406),
    ("index leaf is a table leaf / 0", "corrupt page, cell, or record", 2181285346),
    ("index leaf is a table leaf / 1", "ok", 907975344),
    ("index leaf is a table leaf / 2", "ok", 2629807951),
    ("index leaf is a table leaf / 3", "corrupt page, cell, or record", 2181285346),
    ("index leaf is a table leaf / 4", "corrupt page, cell, or record", 2181285346),
    ("index leaf is a table leaf / 5", "corrupt page, cell, or record", 2181285346),
    ("index record too long / 0", "corrupt page, cell, or record", 1531232789),
    ("index record too long / 1", "ok", 3316636315),
    ("index record too long / 2", "ok", 1200811552),
    ("index record too long / 3", "corrupt page, cell, or record", 1531232789),
    ("index record too long / 4", "corrupt page, cell, or record", 1531232789),
    ("index record too long / 5", "corrupt page, cell, or record", 1531232789),
    ("index record of 0 bytes / 0", "corrupt page, cell, or record", 3181508289),
    ("index record of 0 bytes / 1", "ok", 3294739323),
    ("index record of 0 bytes / 2", "ok", 377683375),
    ("index record of 0 bytes / 3", "corrupt page, cell, or record", 3181508289),
    ("index record of 0 bytes / 4", "corrupt page, cell, or record", 3181508289),
    ("index record of 0 bytes / 5", "corrupt page, cell, or record", 3181508289),
    ("index cells out of order / 0", "ok", 3287773579),
    ("index cells out of order / 1", "ok", 4046083592),
    ("index cells out of order / 2", "ok", 2289005770),
    ("index cells out of order / 3", "corrupt page, cell, or record", 2009643733),
    ("index cells out of order / 4", "corrupt page, cell, or record", 2009643733),
    ("index cells out of order / 5", "corrupt page, cell, or record", 2009643733),
    ("leaf repeated in the place of the one before / 0", "corrupt page, cell, or record", 980233820),
    ("leaf repeated in the place of the one before / 1", "ok", 4201849687),
    ("leaf repeated in the place of the one before / 2", "ok", 3477430870),
    ("leaf repeated in the place of the one before / 3", "corrupt page, cell, or record", 980233820),
    ("leaf repeated in the place of the one before / 4", "corrupt page, cell, or record", 980233820),
    ("leaf repeated in the place of the one before / 5", "corrupt page, cell, or record", 980233820),
    ("free block inside a cell / 0", "corrupt page, cell, or record", 2109767398),
    ("free block inside a cell / 1", "corrupt page, cell, or record", 2109767398),
    ("free block inside a cell / 2", "ok", 2119486198),
    ("free block inside a cell / 3", "corrupt page, cell, or record", 2109767398),
    ("free block inside a cell / 4", "corrupt page, cell, or record", 2109767398),
    ("free block inside a cell / 5", "corrupt page, cell, or record", 2109767398),
    ("free block moved into a cell / 0", "ok", 3845150578),
    ("free block moved into a cell / 1", "corrupt page, cell, or record", 3310988169),
    ("free block moved into a cell / 2", "ok", 3550431512),
    ("free block moved into a cell / 3", "corrupt page, cell, or record", 3310988169),
    ("free block moved into a cell / 4", "corrupt page, cell, or record", 3310988169),
    ("free block moved into a cell / 5", "corrupt page, cell, or record", 3310988169),
    ("free blocks out of order / 0", "corrupt page, cell, or record", 800812522),
    ("free blocks out of order / 1", "corrupt page, cell, or record", 800812522),
    ("free blocks out of order / 2", "ok", 318474229),
    ("free blocks out of order / 3", "corrupt page, cell, or record", 800812522),
    ("free blocks out of order / 4", "corrupt page, cell, or record", 800812522),
    ("free blocks out of order / 5", "corrupt page, cell, or record", 800812522),
    ("free blocks that overlap / 0", "corrupt page, cell, or record", 1339136715),
    ("free blocks that overlap / 1", "corrupt page, cell, or record", 1339136715),
    ("free blocks that overlap / 2", "ok", 2230255674),
    ("free blocks that overlap / 3", "corrupt page, cell, or record", 1339136715),
    ("free blocks that overlap / 4", "corrupt page, cell, or record", 1339136715),
    ("free blocks that overlap / 5", "corrupt page, cell, or record", 1339136715),
    ("cell pointer into the cell before / 0", "corrupt page, cell, or record", 640931194),
    ("cell pointer into the cell before / 1", "corrupt page, cell, or record", 640931194),
    ("cell pointer into the cell before / 2", "ok", 335092019),
    ("cell pointer into the cell before / 3", "corrupt page, cell, or record", 640931194),
    ("cell pointer into the cell before / 4", "corrupt page, cell, or record", 640931194),
    ("cell pointer into the cell before / 5", "corrupt page, cell, or record", 640931194),
    ("more fragments than unused bytes / 0", "ok", 3097544985),
    ("more fragments than unused bytes / 1", "corrupt page, cell, or record", 160314887),
    ("more fragments than unused bytes / 2", "ok", 2376848553),
    ("more fragments than unused bytes / 3", "corrupt page, cell, or record", 160314887),
    ("more fragments than unused bytes / 4", "corrupt page, cell, or record", 160314887),
    ("more fragments than unused bytes / 5", "corrupt page, cell, or record", 160314887),
    ("record header longer than a page / 0", "corrupt page, cell, or record", 659959161),
    ("record header longer than a page / 1", "ok", 580351703),
    ("record header longer than a page / 2", "ok", 3825014062),
    ("record header longer than a page / 3", "corrupt page, cell, or record", 659959161),
    ("record header longer than a page / 4", "corrupt page, cell, or record", 659959161),
    ("record header longer than a page / 5", "corrupt page, cell, or record", 659959161),
    ("record header of 2^64-1 bytes / 0", "corrupt page, cell, or record", 3806491932),
    ("record header of 2^64-1 bytes / 1", "ok", 2341571594),
    ("record header of 2^64-1 bytes / 2", "ok", 2308971618),
    ("record header of 2^64-1 bytes / 3", "corrupt page, cell, or record", 3806491932),
    ("record header of 2^64-1 bytes / 4", "corrupt page, cell, or record", 3806491932),
    ("record header of 2^64-1 bytes / 5", "corrupt page, cell, or record", 3806491932),
    ("more columns than the table has / 0", "corrupt page, cell, or record", 282061665),
    ("more columns than the table has / 1", "ok", 3996873200),
    ("more columns than the table has / 2", "ok", 2757793155),
    ("more columns than the table has / 3", "corrupt page, cell, or record", 282061665),
    ("more columns than the table has / 4", "corrupt page, cell, or record", 282061665),
    ("more columns than the table has / 5", "corrupt page, cell, or record", 282061665),
    ("row number stored twice / 0", "ok", 3436008028),
    ("row number stored twice / 1", "ok", 559519142),
    ("row number stored twice / 2", "ok", 1796617241),
    ("row number stored twice / 3", "corrupt page, cell, or record", 3678624004),
    ("row number stored twice / 4", "corrupt page, cell, or record", 3678624004),
    ("row number stored twice / 5", "corrupt page, cell, or record", 3678624004),
    ("numbers out of order in an index / 0", "ok", 1822673140),
    ("numbers out of order in an index / 1", "ok", 2757190766),
    ("numbers out of order in an index / 2", "ok", 2226980273),
    ("numbers out of order in an index / 3", "corrupt page, cell, or record", 1351378910),
    ("numbers out of order in an index / 4", "corrupt page, cell, or record", 1351378910),
    ("numbers out of order in an index / 5", "corrupt page, cell, or record", 1351378910),
    ("index entries of other rows / 0", "ok", 1962439579),
    ("index entries of other rows / 1", "ok", 4193899227),
    ("index entries of other rows / 2", "ok", 202239145),
    ("index entries of other rows / 3", "ok", 2010018552),
    ("index entries of other rows / 4", "corrupt page, cell, or record", 248199241),
    ("index entries of other rows / 5", "ok", 2798978669),
    ("index of numbers in the place of another / 0", "ok", 1056113399),
    ("index of numbers in the place of another / 1", "ok", 40804556),
    ("index of numbers in the place of another / 2", "ok", 2038350032),
    ("index of numbers in the place of another / 3", "corrupt page, cell, or record", 1761265136),
    ("index of numbers in the place of another / 4", "corrupt page, cell, or record", 1761265136),
    ("index of numbers in the place of another / 5", "corrupt page, cell, or record", 1761265136),
    ("overflow chain goes on past its end / 0", "ok", 690578542),
    ("overflow chain goes on past its end / 1", "ok", 273102616),
    ("overflow chain goes on past its end / 2", "ok", 1972649055),
    ("overflow chain goes on past its end / 3", "corrupt page, cell, or record", 919420608),
    ("overflow chain goes on past its end / 4", "corrupt page, cell, or record", 919420608),
    ("overflow chain goes on past its end / 5", "corrupt page, cell, or record", 919420608),
    ("divider below the rows of its child / 0", "ok", 2195839380),
    ("divider below the rows of its child / 1", "ok", 2049645078),
    ("divider below the rows of its child / 2", "ok", 3819882766),
    ("divider below the rows of its child / 3", "corrupt page, cell, or record", 2272948048),
    ("divider below the rows of its child / 4", "corrupt page, cell, or record", 2272948048),
    ("divider below the rows of its child / 5", "corrupt page, cell, or record", 2272948048),
    ("index entry with text for its row number / 0", "ok", 1043338641),
    ("index entry with text for its row number / 1", "ok", 2233733887),
    ("index entry with text for its row number / 2", "ok", 1824506161),
    ("index entry with text for its row number / 3", "corrupt page, cell, or record", 1296187283),
    ("index entry with text for its row number / 4", "corrupt page, cell, or record", 1296187283),
    ("index entry with text for its row number / 5", "corrupt page, cell, or record", 1296187283),
    ("index entry with a column less / 0", "ok", 2080456663),
    ("index entry with a column less / 1", "ok", 4245119037),
    ("index entry with a column less / 2", "ok", 2193033729),
    ("index entry with a column less / 3", "corrupt page, cell, or record", 4060567349),
    ("index entry with a column less / 4", "corrupt page, cell, or record", 4060567349),
    ("index entry with a column less / 5", "corrupt page, cell, or record", 4060567349),
    ("rows with a column more than the table / 0", "not found", 1793874043),
    ("rows with a column more than the table / 1", "ok", 2292003508),
    ("rows with a column more than the table / 2", "ok", 602092659),
    ("rows with a column more than the table / 3", "corrupt page, cell, or record", 1121135727),
    ("rows with a column more than the table / 4", "corrupt page, cell, or record", 1121135727),
    ("rows with a column more than the table / 5", "corrupt page, cell, or record", 1121135727),
    ("schema row of an unknown kind / 0", "not found", 3628761828),
    ("schema row of an unknown kind / 1", "not found", 3628761828),
    ("schema row of an unknown kind / 2", "ok", 3901273024),
    ("schema row of an unknown kind / 3", "unsupported SQLite feature", 1638874408),
    ("schema row of an unknown kind / 4", "unsupported SQLite feature", 1638874408),
    ("schema row of an unknown kind / 5", "unsupported SQLite feature", 1638874408),
    ("schema row with two names / 0", "not found", 247968959),
    ("schema row with two names / 1", "not found", 247968959),
    ("schema row with two names / 2", "ok", 2691869366),
    ("schema row with two names / 3", "corrupt page, cell, or record", 161730064),
    ("schema row with two names / 4", "corrupt page, cell, or record", 161730064),
    ("schema row with two names / 5", "corrupt page, cell, or record", 161730064),
    ("schema row with another name than its text / 0", "not found", 3835646049),
    ("schema row with another name than its text / 1", "not found", 3835646049),
    ("schema row with another name than its text / 2", "ok", 3907963314),
    ("schema row with another name than its text / 3", "corrupt page, cell, or record", 3832018835),
    ("schema row with another name than its text / 4", "corrupt page, cell, or record", 3832018835),
    ("schema row with another name than its text / 5", "corrupt page, cell, or record", 3832018835),
    ("schema index with another name than its text / 0", "ok", 1496746723),
    ("schema index with another name than its text / 1", "ok", 2128320151),
    ("schema index with another name than its text / 2", "ok", 4120478670),
    ("schema index with another name than its text / 3", "corrupt page, cell, or record", 3406592126),
    ("schema index with another name than its text / 4", "corrupt page, cell, or record", 3406592126),
    ("schema index with another name than its text / 5", "corrupt page, cell, or record", 3406592126),
    ("schema index of a table that is not there / 0", "ok", 2411563195),
    ("schema index of a table that is not there / 1", "ok", 4128102155),
    ("schema index of a table that is not there / 2", "ok", 3140507506),
    ("schema index of a table that is not there / 3", "corrupt page, cell, or record", 1130628587),
    ("schema index of a table that is not there / 4", "corrupt page, cell, or record", 1130628587),
    ("schema index of a table that is not there / 5", "corrupt page, cell, or record", 1130628587),
    ("two schema rows of one name / 0", "ok", 1133453816),
    ("two schema rows of one name / 1", "ok", 3702624830),
    ("two schema rows of one name / 2", "ok", 1708894371),
    ("two schema rows of one name / 3", "corrupt page, cell, or record", 2158344033),
    ("two schema rows of one name / 4", "corrupt page, cell, or record", 2158344033),
    ("two schema rows of one name / 5", "corrupt page, cell, or record", 2158344033),
    ("child whose divider runs off the page / 0", "ok", 2318384313),
    ("child whose divider runs off the page / 1", "corrupt page, cell, or record", 403775460),
    ("child whose divider runs off the page / 2", "ok", 91236986),
    ("child whose divider runs off the page / 3", "corrupt page, cell, or record", 403775460),
    ("child whose divider runs off the page / 4", "corrupt page, cell, or record", 403775460),
    ("child whose divider runs off the page / 5", "corrupt page, cell, or record", 403775460),
    ("more fragments than all the cells take / 0", "ok", 666366965),
    ("more fragments than all the cells take / 1", "corrupt page, cell, or record", 2643958736),
    ("more fragments than all the cells take / 2", "ok", 1387591067),
    ("more fragments than all the cells take / 3", "corrupt page, cell, or record", 2643958736),
    ("more fragments than all the cells take / 4", "corrupt page, cell, or record", 2643958736),
    ("more fragments than all the cells take / 5", "corrupt page, cell, or record", 2643958736),
    ("clustered table with no key / 0", "corrupt page, cell, or record", 2825891084),
    ("clustered table with no key / 1", "corrupt page, cell, or record", 2825891084),
    ("clustered table with no key / 2", "corrupt page, cell, or record", 2825891084),
    ("clustered table with no key / 3", "corrupt page, cell, or record", 2825891084),
    ("clustered table with no key / 4", "corrupt page, cell, or record", 2825891084),
    ("clustered table with no key / 5", "corrupt page, cell, or record", 2825891084),
    ("table with no readable column / 0", "corrupt page, cell, or record", 2692903961),
    ("table with no readable column / 1", "corrupt page, cell, or record", 2692903961),
    ("table with no readable column / 2", "corrupt page, cell, or record", 2692903961),
    ("table with no readable column / 3", "corrupt page, cell, or record", 2692903961),
    ("table with no readable column / 4", "corrupt page, cell, or record", 2692903961),
    ("table with no readable column / 5", "corrupt page, cell, or record", 2692903961),
    ("schema root of an index is 0 / 0", "corrupt page, cell, or record", 3681299811),
    ("schema root of an index is 0 / 1", "corrupt page, cell, or record", 3681299811),
    ("schema root of an index is 0 / 2", "corrupt page, cell, or record", 3681299811),
    ("schema root of an index is 0 / 3", "corrupt page, cell, or record", 3681299811),
    ("schema root of an index is 0 / 4", "corrupt page, cell, or record", 3681299811),
    ("schema root of an index is 0 / 5", "corrupt page, cell, or record", 3681299811),
    ("schema root of an index is 1 / 0", "corrupt page, cell, or record", 3816325685),
    ("schema root of an index is 1 / 1", "corrupt page, cell, or record", 3816325685),
    ("schema root of an index is 1 / 2", "corrupt page, cell, or record", 3816325685),
    ("schema root of an index is 1 / 3", "corrupt page, cell, or record", 3816325685),
    ("schema root of an index is 1 / 4", "corrupt page, cell, or record", 3816325685),
    ("schema root of an index is 1 / 5", "corrupt page, cell, or record", 3816325685),
    ("schema format 2 / 0", "ok", 4244111663),
    ("schema format 2 / 1", "ok", 1305506240),
    ("schema format 2 / 2", "ok", 3789277373),
    ("schema format 2 / 3", "unsupported SQLite feature", 814381073),
    ("schema format 2 / 4", "unsupported SQLite feature", 814381073),
    ("schema format 2 / 5", "unsupported SQLite feature", 814381073),
    ("schema format 5 / 0", "not a SQLite 3 database", 3076461004),
    ("schema format 5 / 1", "not a SQLite 3 database", 3076461004),
    ("schema format 5 / 2", "not a SQLite 3 database", 3076461004),
    ("schema format 5 / 3", "not a SQLite 3 database", 3076461004),
    ("schema format 5 / 4", "not a SQLite 3 database", 3076461004),
    ("schema format 5 / 5", "not a SQLite 3 database", 3076461004),
    ("schema with 65535 cells / 0", "corrupt page, cell, or record", 980443091),
    ("schema with 65535 cells / 1", "corrupt page, cell, or record", 980443091),
    ("schema with 65535 cells / 2", "corrupt page, cell, or record", 980443091),
    ("schema with 65535 cells / 3", "corrupt page, cell, or record", 980443091),
    ("schema with 65535 cells / 4", "corrupt page, cell, or record", 980443091),
    ("schema with 65535 cells / 5", "corrupt page, cell, or record", 980443091),
    ("schema cell pointer before the header / 0", "corrupt page, cell, or record", 202978066),
    ("schema cell pointer before the header / 1", "corrupt page, cell, or record", 202978066),
    ("schema cell pointer before the header / 2", "corrupt page, cell, or record", 202978066),
    ("schema cell pointer before the header / 3", "corrupt page, cell, or record", 202978066),
    ("schema cell pointer before the header / 4", "corrupt page, cell, or record", 202978066),
    ("schema cell pointer before the header / 5", "corrupt page, cell, or record", 202978066),
    ("schema free block before the header / 0", "corrupt page, cell, or record", 1812242429),
    ("schema free block before the header / 1", "corrupt page, cell, or record", 1812242429),
    ("schema free block before the header / 2", "corrupt page, cell, or record", 1812242429),
    ("schema free block before the header / 3", "corrupt page, cell, or record", 1812242429),
    ("schema free block before the header / 4", "corrupt page, cell, or record", 1812242429),
    ("schema free block before the header / 5", "corrupt page, cell, or record", 1812242429),
    ("schema root of the table is 0 / 0", "corrupt page, cell, or record", 2671265592),
    ("schema root of the table is 0 / 1", "corrupt page, cell, or record", 2671265592),
    ("schema root of the table is 0 / 2", "corrupt page, cell, or record", 2671265592),
    ("schema root of the table is 0 / 3", "corrupt page, cell, or record", 2671265592),
    ("schema root of the table is 0 / 4", "corrupt page, cell, or record", 2671265592),
    ("schema root of the table is 0 / 5", "corrupt page, cell, or record", 2671265592),
    ("schema root of the table is 1 / 0", "corrupt page, cell, or record", 1853434697),
    ("schema root of the table is 1 / 1", "corrupt page, cell, or record", 1853434697),
    ("schema root of the table is 1 / 2", "corrupt page, cell, or record", 1853434697),
    ("schema root of the table is 1 / 3", "corrupt page, cell, or record", 1853434697),
    ("schema root of the table is 1 / 4", "corrupt page, cell, or record", 1853434697),
    ("schema root of the table is 1 / 5", "corrupt page, cell, or record", 1853434697),
    ("schema root of the table is the index / 0", "corrupt page, cell, or record", 2933697753),
    ("schema root of the table is the index / 1", "corrupt page, cell, or record", 2933697753),
    ("schema root of the table is the index / 2", "ok", 3255158271),
    ("schema root of the table is the index / 3", "corrupt page, cell, or record", 2933697753),
    ("schema root of the table is the index / 4", "corrupt page, cell, or record", 2933697753),
    ("schema root of the table is the index / 5", "corrupt page, cell, or record", 2933697753),
    ("schema root of the table is free / 0", "corrupt page, cell, or record", 1596365297),
    ("schema root of the table is free / 1", "corrupt page, cell, or record", 1596365297),
    ("schema root of the table is free / 2", "corrupt page, cell, or record", 1596365297),
    ("schema root of the table is free / 3", "corrupt page, cell, or record", 1596365297),
    ("schema root of the table is free / 4", "corrupt page, cell, or record", 1596365297),
    ("schema root of the table is free / 5", "corrupt page, cell, or record", 1596365297),
    ("intact log / 0", "ok", 2348452792),
    ("intact log / 1", "ok", 2419859771),
    ("intact log / 2", "ok", 3095686705),
    ("intact big-endian log / 0", "ok", 2348452792),
    ("intact big-endian log / 1", "ok", 2419859771),
    ("intact big-endian log / 2", "ok", 3095686705),
    ("empty log / 0", "corrupt page, cell, or record", 1414277323),
    ("empty log / 1", "corrupt page, cell, or record", 1414277323),
    ("empty log / 2", "corrupt page, cell, or record", 1414277323),
    ("half a log header / 0", "corrupt page, cell, or record", 1414277323),
    ("half a log header / 1", "corrupt page, cell, or record", 1414277323),
    ("half a log header / 2", "corrupt page, cell, or record", 1414277323),
    ("log header only / 0", "corrupt page, cell, or record", 1414277323),
    ("log header only / 1", "corrupt page, cell, or record", 1414277323),
    ("log header only / 2", "corrupt page, cell, or record", 1414277323),
    ("half a frame header / 0", "corrupt page, cell, or record", 1414277323),
    ("half a frame header / 1", "corrupt page, cell, or record", 1414277323),
    ("half a frame header / 2", "corrupt page, cell, or record", 1414277323),
    ("half a frame / 0", "corrupt page, cell, or record", 1414277323),
    ("half a frame / 1", "corrupt page, cell, or record", 1414277323),
    ("half a frame / 2", "corrupt page, cell, or record", 1414277323),
    ("last byte of the log missing / 0", "corrupt page, cell, or record", 1414277323),
    ("last byte of the log missing / 1", "corrupt page, cell, or record", 1414277323),
    ("last byte of the log missing / 2", "corrupt page, cell, or record", 1414277323),
    ("half of a transaction / 0", "corrupt page, cell, or record", 1414277323),
    ("half of a transaction / 1", "corrupt page, cell, or record", 1414277323),
    ("half of a transaction / 2", "corrupt page, cell, or record", 1414277323),
    ("unknown log magic / 0", "corrupt page, cell, or record", 1414277323),
    ("unknown log magic / 1", "corrupt page, cell, or record", 1414277323),
    ("unknown log magic / 2", "corrupt page, cell, or record", 1414277323),
    ("unknown log version / 0", "unsupported SQLite feature", 4048226786),
    ("unknown log version / 1", "unsupported SQLite feature", 4048226786),
    ("unknown log version / 2", "unsupported SQLite feature", 4048226786),
    ("log page size 0 / 0", "corrupt page, cell, or record", 1414277323),
    ("log page size 0 / 1", "corrupt page, cell, or record", 1414277323),
    ("log page size 0 / 2", "corrupt page, cell, or record", 1414277323),
    ("log page size 1024 / 0", "corrupt page, cell, or record", 1414277323),
    ("log page size 1024 / 1", "corrupt page, cell, or record", 1414277323),
    ("log page size 1024 / 2", "corrupt page, cell, or record", 1414277323),
    ("log page size 2^31 / 0", "corrupt page, cell, or record", 1414277323),
    ("log page size 2^31 / 1", "corrupt page, cell, or record", 1414277323),
    ("log page size 2^31 / 2", "corrupt page, cell, or record", 1414277323),
    ("checkpoint number 2^32-1 / 0", "ok", 2348452792),
    ("checkpoint number 2^32-1 / 1", "ok", 2419859771),
    ("checkpoint number 2^32-1 / 2", "ok", 3095686705),
    ("bad log header checksum / 0", "corrupt page, cell, or record", 1414277323),
    ("bad log header checksum / 1", "corrupt page, cell, or record", 1414277323),
    ("bad log header checksum / 2", "corrupt page, cell, or record", 1414277323),
    ("bad checksum of the first frame / 0", "corrupt page, cell, or record", 1414277323),
    ("bad checksum of the first frame / 1", "corrupt page, cell, or record", 1414277323),
    ("bad checksum of the first frame / 2", "corrupt page, cell, or record", 1414277323),
    ("bad checksum of the third frame / 0", "corrupt page, cell, or record", 1414277323),
    ("bad checksum of the third frame / 1", "corrupt page, cell, or record", 1414277323),
    ("bad checksum of the third frame / 2", "corrupt page, cell, or record", 1414277323),
    ("other salt in the third frame / 0", "corrupt page, cell, or record", 1414277323),
    ("other salt in the third frame / 1", "corrupt page, cell, or record", 1414277323),
    ("other salt in the third frame / 2", "corrupt page, cell, or record", 1414277323),
    ("frame of page 0 / 0", "corrupt page, cell, or record", 1414277323),
    ("frame of page 0 / 1", "corrupt page, cell, or record", 1414277323),
    ("frame of page 0 / 2", "corrupt page, cell, or record", 1414277323),
    ("frame of page 2^32-1 / 0", "corrupt page, cell, or record", 1414277323),
    ("frame of page 2^32-1 / 1", "corrupt page, cell, or record", 1414277323),
    ("frame of page 2^32-1 / 2", "corrupt page, cell, or record", 1414277323),
    ("frame past the committed size / 0", "ok", 2348452792),
    ("frame past the committed size / 1", "ok", 2419859771),
    ("frame past the committed size / 2", "ok", 3095686705),
    ("commit of 1 page / 0", "unexpected end of file", 3583466092),
    ("commit of 1 page / 1", "unexpected end of file", 3583466092),
    ("commit of 1 page / 2", "unexpected end of file", 3583466092),
    ("commit one page short / 0", "unexpected end of file", 3583466092),
    ("commit one page short / 1", "unexpected end of file", 3583466092),
    ("commit one page short / 2", "unexpected end of file", 3583466092),
    ("commit one page over / 0", "unexpected end of file", 3583466092),
    ("commit one page over / 1", "unexpected end of file", 3583466092),
    ("commit one page over / 2", "unexpected end of file", 3583466092),
    ("commit of 2^32-1 pages / 0", "corrupt page, cell, or record", 1414277323),
    ("commit of 2^32-1 pages / 1", "corrupt page, cell, or record", 1414277323),
    ("commit of 2^32-1 pages / 2", "corrupt page, cell, or record", 1414277323),
    ("no commit / 0", "corrupt page, cell, or record", 1414277323),
    ("no commit / 1", "corrupt page, cell, or record", 1414277323),
    ("no commit / 2", "corrupt page, cell, or record", 1414277323),
    ("logged page 1 with another page size / 0", "corrupt page, cell, or record", 1414277323),
    ("logged page 1 with another page size / 1", "corrupt page, cell, or record", 1414277323),
    ("logged page 1 with another page size / 2", "corrupt page, cell, or record", 1414277323),
    ("logged page 1 with another page count / 0", "unexpected end of file", 3583466092),
    ("logged page 1 with another page count / 1", "unexpected end of file", 3583466092),
    ("logged page 1 with another page count / 2", "unexpected end of file", 3583466092),
    ("logged root is its own child / 0", "corrupt page, cell, or record", 1414277323),
    ("logged root is its own child / 1", "corrupt page, cell, or record", 1414277323),
    ("logged root is its own child / 2", "corrupt page, cell, or record", 1414277323),
    ("logged leaf with 65535 cells / 0", "corrupt page, cell, or record", 1414277323),
    ("logged leaf with 65535 cells / 1", "corrupt page, cell, or record", 1414277323),
    ("logged leaf with 65535 cells / 2", "corrupt page, cell, or record", 1414277323),
    ("logged overflow page links to itself / 0", "ok", 527092060),
    ("logged overflow page links to itself / 1", "corrupt page, cell, or record", 1414277323),
    ("logged overflow page links to itself / 2", "corrupt page, cell, or record", 1414277323),
    ("log supplies the last pages / 0", "ok", 1991571280),
    ("log supplies the last pages / 1", "ok", 2419859771),
    ("log supplies the last pages / 2", "ok", 3095686705),
    ("log and database lack a page / 0", "unexpected end of file", 16964344),
    ("log and database lack a page / 1", "unexpected end of file", 16964344),
    ("log and database lack a page / 2", "unexpected end of file", 16964344),
    ("database cut inside a page of the log / 0", "ok", 1636890639),
    ("database cut inside a page of the log / 1", "ok", 2419859771),
    ("database cut inside a page of the log / 2", "ok", 3095686705),
    ("log beside an empty database / 0", "corrupt page, cell, or record", 2437507420),
    ("log beside an empty database / 1", "corrupt page, cell, or record", 2437507420),
    ("log beside an empty database / 2", "corrupt page, cell, or record", 2437507420),
    ("log with fewer pages than the database lacks / 0", "unexpected end of file", 16964344),
    ("log with fewer pages than the database lacks / 1", "unexpected end of file", 16964344),
    ("log with fewer pages than the database lacks / 2", "unexpected end of file", 16964344),
    ("auto_vacuum=1, intact / 0", "ok", 2212498057),
    ("auto_vacuum=1, intact / 1", "ok", 3230524888),
    ("auto_vacuum=1, intact / 2", "ok", 612354304),
    ("auto_vacuum=1, intact / 3", "unsupported SQLite feature", 3790570762),
    ("auto_vacuum=1, intact / 4", "unsupported SQLite feature", 3790570762),
    ("auto_vacuum=1, intact / 5", "unsupported SQLite feature", 3790570762),
    ("auto_vacuum=1, pointer map of zeros / 0", "ok", 4057373259),
    ("auto_vacuum=1, pointer map of zeros / 1", "ok", 1920208874),
    ("auto_vacuum=1, pointer map of zeros / 2", "ok", 2138677402),
    ("auto_vacuum=1, pointer map of zeros / 3", "unsupported SQLite feature", 298146010),
    ("auto_vacuum=1, pointer map of zeros / 4", "unsupported SQLite feature", 298146010),
    ("auto_vacuum=1, pointer map of zeros / 5", "unsupported SQLite feature", 298146010),
    ("auto_vacuum=1, pointer map of 255s / 0", "ok", 3386233148),
    ("auto_vacuum=1, pointer map of 255s / 1", "ok", 3962613334),
    ("auto_vacuum=1, pointer map of 255s / 2", "ok", 856709173),
    ("auto_vacuum=1, pointer map of 255s / 3", "unsupported SQLite feature", 515133803),
    ("auto_vacuum=1, pointer map of 255s / 4", "unsupported SQLite feature", 515133803),
    ("auto_vacuum=1, pointer map of 255s / 5", "unsupported SQLite feature", 515133803),
    ("auto_vacuum=1, pointer map entry of an unknown kind / 0", "ok", 1496353668),
    ("auto_vacuum=1, pointer map entry of an unknown kind / 1", "ok", 4227514411),
    ("auto_vacuum=1, pointer map entry of an unknown kind / 2", "ok", 316468202),
    ("auto_vacuum=1, pointer map entry of an unknown kind / 3", "unsupported SQLite feature", 3190815156),
    ("auto_vacuum=1, pointer map entry of an unknown kind / 4", "unsupported SQLite feature", 3190815156),
    ("auto_vacuum=1, pointer map entry of an unknown kind / 5", "unsupported SQLite feature", 3190815156),
    ("auto_vacuum=1, pointer map entry with another parent / 0", "ok", 949562844),
    ("auto_vacuum=1, pointer map entry with another parent / 1", "ok", 4106652431),
    ("auto_vacuum=1, pointer map entry with another parent / 2", "ok", 613913499),
    ("auto_vacuum=1, pointer map entry with another parent / 3", "unsupported SQLite feature", 4002762143),
    ("auto_vacuum=1, pointer map entry with another parent / 4", "unsupported SQLite feature", 4002762143),
    ("auto_vacuum=1, pointer map entry with another parent / 5", "unsupported SQLite feature", 4002762143),
    ("auto_vacuum=1, pointer map entry that is its own parent / 0", "ok", 2221137221),
    ("auto_vacuum=1, pointer map entry that is its own parent / 1", "ok", 2345716569),
    ("auto_vacuum=1, pointer map entry that is its own parent / 2", "ok", 1001281688),
    ("auto_vacuum=1, pointer map entry that is its own parent / 3", "unsupported SQLite feature", 2703158104),
    ("auto_vacuum=1, pointer map entry that is its own parent / 4", "unsupported SQLite feature", 2703158104),
    ("auto_vacuum=1, pointer map entry that is its own parent / 5", "unsupported SQLite feature", 2703158104),
    ("auto_vacuum=1, pointer map entry of a parent past the end / 0", "ok", 4271180782),
    ("auto_vacuum=1, pointer map entry of a parent past the end / 1", "ok", 858477639),
    ("auto_vacuum=1, pointer map entry of a parent past the end / 2", "ok", 2228048819),
    ("auto_vacuum=1, pointer map entry of a parent past the end / 3", "unsupported SQLite feature", 3338028661),
    ("auto_vacuum=1, pointer map entry of a parent past the end / 4", "unsupported SQLite feature", 3338028661),
    ("auto_vacuum=1, pointer map entry of a parent past the end / 5", "unsupported SQLite feature", 3338028661),
    ("auto_vacuum=1, used page is free in the pointer map / 0", "ok", 3357018839),
    ("auto_vacuum=1, used page is free in the pointer map / 1", "ok", 970939370),
    ("auto_vacuum=1, used page is free in the pointer map / 2", "ok", 1465967688),
    ("auto_vacuum=1, used page is free in the pointer map / 3", "unsupported SQLite feature", 3214004023),
    ("auto_vacuum=1, used page is free in the pointer map / 4", "unsupported SQLite feature", 3214004023),
    ("auto_vacuum=1, used page is free in the pointer map / 5", "unsupported SQLite feature", 3214004023),
    ("auto_vacuum=1, child is the pointer map / 0", "corrupt page, cell, or record", 3113682137),
    ("auto_vacuum=1, child is the pointer map / 1", "ok", 2271704626),
    ("auto_vacuum=1, child is the pointer map / 2", "ok", 637606193),
    ("auto_vacuum=1, child is the pointer map / 3", "unsupported SQLite feature", 3041599163),
    ("auto_vacuum=1, child is the pointer map / 4", "unsupported SQLite feature", 3041599163),
    ("auto_vacuum=1, child is the pointer map / 5", "unsupported SQLite feature", 3041599163),
    ("auto_vacuum=1, overflow page links to the pointer map / 0", "ok", 2454765114),
    ("auto_vacuum=1, overflow page links to the pointer map / 1", "ok", 3691723572),
    ("auto_vacuum=1, overflow page links to the pointer map / 2", "ok", 2473536230),
    ("auto_vacuum=1, overflow page links to the pointer map / 3", "unsupported SQLite feature", 3049185736),
    ("auto_vacuum=1, overflow page links to the pointer map / 4", "unsupported SQLite feature", 3049185736),
    ("auto_vacuum=1, overflow page links to the pointer map / 5", "unsupported SQLite feature", 3049185736),
    ("auto_vacuum=1, freelist trunk is the pointer map / 0", "ok", 2380356613),
    ("auto_vacuum=1, freelist trunk is the pointer map / 1", "ok", 596027707),
    ("auto_vacuum=1, freelist trunk is the pointer map / 2", "ok", 3007275993),
    ("auto_vacuum=1, freelist trunk is the pointer map / 3", "unsupported SQLite feature", 3528244727),
    ("auto_vacuum=1, freelist trunk is the pointer map / 4", "unsupported SQLite feature", 3528244727),
    ("auto_vacuum=1, freelist trunk is the pointer map / 5", "unsupported SQLite feature", 3528244727),
    ("auto_vacuum=1, free leaf is the pointer map / 0", "ok", 2151048125),
    ("auto_vacuum=1, free leaf is the pointer map / 1", "ok", 1822359634),
    ("auto_vacuum=1, free leaf is the pointer map / 2", "ok", 4258708560),
    ("auto_vacuum=1, free leaf is the pointer map / 3", "unsupported SQLite feature", 2194778479),
    ("auto_vacuum=1, free leaf is the pointer map / 4", "unsupported SQLite feature", 2194778479),
    ("auto_vacuum=1, free leaf is the pointer map / 5", "unsupported SQLite feature", 2194778479),
    ("auto_vacuum=1, root of the table is the pointer map / 0", "corrupt page, cell, or record", 910276365),
    ("auto_vacuum=1, root of the table is the pointer map / 1", "corrupt page, cell, or record", 910276365),
    ("auto_vacuum=1, root of the table is the pointer map / 2", "ok", 1548287052),
    ("auto_vacuum=1, root of the table is the pointer map / 3", "unsupported SQLite feature", 2370054244),
    ("auto_vacuum=1, root of the table is the pointer map / 4", "unsupported SQLite feature", 2370054244),
    ("auto_vacuum=1, root of the table is the pointer map / 5", "unsupported SQLite feature", 2370054244),
    ("auto_vacuum=1, largest root 1 / 0", "ok", 1301332555),
    ("auto_vacuum=1, largest root 1 / 1", "ok", 2825617003),
    ("auto_vacuum=1, largest root 1 / 2", "ok", 2565817655),
    ("auto_vacuum=1, largest root 1 / 3", "unsupported SQLite feature", 715568237),
    ("auto_vacuum=1, largest root 1 / 4", "unsupported SQLite feature", 715568237),
    ("auto_vacuum=1, largest root 1 / 5", "unsupported SQLite feature", 715568237),
    ("auto_vacuum=1, largest root is the pointer map / 0", "ok", 2224433742),
    ("auto_vacuum=1, largest root is the pointer map / 1", "ok", 3039996853),
    ("auto_vacuum=1, largest root is the pointer map / 2", "ok", 3356322247),
    ("auto_vacuum=1, largest root is the pointer map / 3", "unsupported SQLite feature", 3978292183),
    ("auto_vacuum=1, largest root is the pointer map / 4", "unsupported SQLite feature", 3978292183),
    ("auto_vacuum=1, largest root is the pointer map / 5", "unsupported SQLite feature", 3978292183),
    ("auto_vacuum=1, largest root past the end / 0", "ok", 452808673),
    ("auto_vacuum=1, largest root past the end / 1", "ok", 1638767596),
    ("auto_vacuum=1, largest root past the end / 2", "ok", 1618773750),
    ("auto_vacuum=1, largest root past the end / 3", "unsupported SQLite feature", 1377941530),
    ("auto_vacuum=1, largest root past the end / 4", "unsupported SQLite feature", 1377941530),
    ("auto_vacuum=1, largest root past the end / 5", "unsupported SQLite feature", 1377941530),
    ("auto_vacuum=1, largest root 2^32-1 / 0", "ok", 525226706),
    ("auto_vacuum=1, largest root 2^32-1 / 1", "ok", 2450195948),
    ("auto_vacuum=1, largest root 2^32-1 / 2", "ok", 58172677),
    ("auto_vacuum=1, largest root 2^32-1 / 3", "unsupported SQLite feature", 1657023676),
    ("auto_vacuum=1, largest root 2^32-1 / 4", "unsupported SQLite feature", 1657023676),
    ("auto_vacuum=1, largest root 2^32-1 / 5", "unsupported SQLite feature", 1657023676),
    ("auto_vacuum=1, largest root 0 / 0", "ok", 1757093346),
    ("auto_vacuum=1, largest root 0 / 1", "ok", 1818506921),
    ("auto_vacuum=1, largest root 0 / 2", "ok", 1333563909),
    ("auto_vacuum=1, largest root 0 / 3", "corrupt page, cell, or record", 1071131577),
    ("auto_vacuum=1, largest root 0 / 4", "corrupt page, cell, or record", 1071131577),
    ("auto_vacuum=1, largest root 0 / 5", "corrupt page, cell, or record", 1071131577),
    ("auto_vacuum=1, vacuum mode 2^32-1 / 0", "ok", 4013697313),
    ("auto_vacuum=1, vacuum mode 2^32-1 / 1", "ok", 4063118035),
    ("auto_vacuum=1, vacuum mode 2^32-1 / 2", "ok", 3042375239),
    ("auto_vacuum=1, vacuum mode 2^32-1 / 3", "unsupported SQLite feature", 4273765034),
    ("auto_vacuum=1, vacuum mode 2^32-1 / 4", "unsupported SQLite feature", 4273765034),
    ("auto_vacuum=1, vacuum mode 2^32-1 / 5", "unsupported SQLite feature", 4273765034),
    ("auto_vacuum=1, cut after the pointer map / 0", "unexpected end of file", 3029399353),
    ("auto_vacuum=1, cut after the pointer map / 1", "unexpected end of file", 3029399353),
    ("auto_vacuum=1, cut after the pointer map / 2", "unexpected end of file", 3029399353),
    ("auto_vacuum=1, cut after the pointer map / 3", "unexpected end of file", 3029399353),
    ("auto_vacuum=1, cut after the pointer map / 4", "unexpected end of file", 3029399353),
    ("auto_vacuum=1, cut after the pointer map / 5", "unexpected end of file", 3029399353),
    ("auto_vacuum=1, last page missing / 0", "unexpected end of file", 2490524081),
    ("auto_vacuum=1, last page missing / 1", "unexpected end of file", 2490524081),
    ("auto_vacuum=1, last page missing / 2", "unexpected end of file", 2490524081),
    ("auto_vacuum=1, last page missing / 3", "unexpected end of file", 2490524081),
    ("auto_vacuum=1, last page missing / 4", "unexpected end of file", 2490524081),
    ("auto_vacuum=1, last page missing / 5", "unexpected end of file", 2490524081),
    ("auto_vacuum=2, intact / 0", "ok", 111596490),
    ("auto_vacuum=2, intact / 1", "ok", 356014693),
    ("auto_vacuum=2, intact / 2", "ok", 3318396353),
    ("auto_vacuum=2, intact / 3", "unsupported SQLite feature", 4156932173),
    ("auto_vacuum=2, intact / 4", "unsupported SQLite feature", 4156932173),
    ("auto_vacuum=2, intact / 5", "unsupported SQLite feature", 4156932173),
    ("auto_vacuum=2, pointer map of zeros / 0", "ok", 252450176),
    ("auto_vacuum=2, pointer map of zeros / 1", "ok", 331634701),
    ("auto_vacuum=2, pointer map of zeros / 2", "ok", 444371094),
    ("auto_vacuum=2, pointer map of zeros / 3", "unsupported SQLite feature", 4008658957),
    ("auto_vacuum=2, pointer map of zeros / 4", "unsupported SQLite feature", 4008658957),
    ("auto_vacuum=2, pointer map of zeros / 5", "unsupported SQLite feature", 4008658957),
    ("auto_vacuum=2, pointer map of 255s / 0", "ok", 1859255476),
    ("auto_vacuum=2, pointer map of 255s / 1", "ok", 1252485181),
    ("auto_vacuum=2, pointer map of 255s / 2", "ok", 1279955920),
    ("auto_vacuum=2, pointer map of 255s / 3", "unsupported SQLite feature", 802915021),
    ("auto_vacuum=2, pointer map of 255s / 4", "unsupported SQLite feature", 802915021),
    ("auto_vacuum=2, pointer map of 255s / 5", "unsupported SQLite feature", 802915021),
    ("auto_vacuum=2, pointer map entry of an unknown kind / 0", "ok", 183388327),
    ("auto_vacuum=2, pointer map entry of an unknown kind / 1", "ok", 2464077323),
    ("auto_vacuum=2, pointer map entry of an unknown kind / 2", "ok", 3361715247),
    ("auto_vacuum=2, pointer map entry of an unknown kind / 3", "unsupported SQLite feature", 1543892002),
    ("auto_vacuum=2, pointer map entry of an unknown kind / 4", "unsupported SQLite feature", 1543892002),
    ("auto_vacuum=2, pointer map entry of an unknown kind / 5", "unsupported SQLite feature", 1543892002),
    ("auto_vacuum=2, pointer map entry with another parent / 0", "ok", 2268534566),
    ("auto_vacuum=2, pointer map entry with another parent / 1", "ok", 2699376477),
    ("auto_vacuum=2, pointer map entry with another parent / 2", "ok", 3719877885),
    ("auto_vacuum=2, pointer map entry with another parent / 3", "unsupported SQLite feature", 2080946969),
    ("auto_vacuum=2, pointer map entry with another parent / 4", "unsupported SQLite feature", 2080946969),
    ("auto_vacuum=2, pointer map entry with another parent / 5", "unsupported SQLite feature", 2080946969),
    ("auto_vacuum=2, pointer map entry that is its own parent / 0", "ok", 1773942022),
    ("auto_vacuum=2, pointer map entry that is its own parent / 1", "ok", 2616400403),
    ("auto_vacuum=2, pointer map entry that is its own parent / 2", "ok", 790639699),
    ("auto_vacuum=2, pointer map entry that is its own parent / 3", "unsupported SQLite feature", 972253956),
    ("auto_vacuum=2, pointer map entry that is its own parent / 4", "unsupported SQLite feature", 972253956),
    ("auto_vacuum=2, pointer map entry that is its own parent / 5", "unsupported SQLite feature", 972253956),
    ("auto_vacuum=2, pointer map entry of a parent past the end / 0", "ok", 161065698),
    ("auto_vacuum=2, pointer map entry of a parent past the end / 1", "ok", 3676471927),
    ("auto_vacuum=2, pointer map entry of a parent past the end / 2", "ok", 3429034625),
    ("auto_vacuum=2, pointer map entry of a parent past the end / 3", "unsupported SQLite feature", 1751907823),
    ("auto_vacuum=2, pointer map entry of a parent past the end / 4", "unsupported SQLite feature", 1751907823),
    ("auto_vacuum=2, pointer map entry of a parent past the end / 5", "unsupported SQLite feature", 1751907823),
    ("auto_vacuum=2, used page is free in the pointer map / 0", "ok", 1331548617),
    ("auto_vacuum=2, used page is free in the pointer map / 1", "ok", 3390546364),
    ("auto_vacuum=2, used page is free in the pointer map / 2", "ok", 983145995),
    ("auto_vacuum=2, used page is free in the pointer map / 3", "unsupported SQLite feature", 1172451577),
    ("auto_vacuum=2, used page is free in the pointer map / 4", "unsupported SQLite feature", 1172451577),
    ("auto_vacuum=2, used page is free in the pointer map / 5", "unsupported SQLite feature", 1172451577),
    ("auto_vacuum=2, child is the pointer map / 0", "corrupt page, cell, or record", 4222136755),
    ("auto_vacuum=2, child is the pointer map / 1", "ok", 375387670),
    ("auto_vacuum=2, child is the pointer map / 2", "ok", 2727359443),
    ("auto_vacuum=2, child is the pointer map / 3", "unsupported SQLite feature", 3439895982),
    ("auto_vacuum=2, child is the pointer map / 4", "unsupported SQLite feature", 3439895982),
    ("auto_vacuum=2, child is the pointer map / 5", "unsupported SQLite feature", 3439895982),
    ("auto_vacuum=2, overflow page links to the pointer map / 0", "ok", 3620489030),
    ("auto_vacuum=2, overflow page links to the pointer map / 1", "ok", 289772410),
    ("auto_vacuum=2, overflow page links to the pointer map / 2", "ok", 3629099650),
    ("auto_vacuum=2, overflow page links to the pointer map / 3", "unsupported SQLite feature", 2779222226),
    ("auto_vacuum=2, overflow page links to the pointer map / 4", "unsupported SQLite feature", 2779222226),
    ("auto_vacuum=2, overflow page links to the pointer map / 5", "unsupported SQLite feature", 2779222226),
    ("auto_vacuum=2, freelist trunk is the pointer map / 0", "ok", 3272882512),
    ("auto_vacuum=2, freelist trunk is the pointer map / 1", "ok", 549132250),
    ("auto_vacuum=2, freelist trunk is the pointer map / 2", "ok", 2872709655),
    ("auto_vacuum=2, freelist trunk is the pointer map / 3", "unsupported SQLite feature", 1157945981),
    ("auto_vacuum=2, freelist trunk is the pointer map / 4", "unsupported SQLite feature", 1157945981),
    ("auto_vacuum=2, freelist trunk is the pointer map / 5", "unsupported SQLite feature", 1157945981),
    ("auto_vacuum=2, free leaf is the pointer map / 0", "ok", 4294417503),
    ("auto_vacuum=2, free leaf is the pointer map / 1", "ok", 1468046311),
    ("auto_vacuum=2, free leaf is the pointer map / 2", "ok", 821242382),
    ("auto_vacuum=2, free leaf is the pointer map / 3", "unsupported SQLite feature", 1438887996),
    ("auto_vacuum=2, free leaf is the pointer map / 4", "unsupported SQLite feature", 1438887996),
    ("auto_vacuum=2, free leaf is the pointer map / 5", "unsupported SQLite feature", 1438887996),
    ("auto_vacuum=2, root of the table is the pointer map / 0", "corrupt page, cell, or record", 2846697367),
    ("auto_vacuum=2, root of the table is the pointer map / 1", "corrupt page, cell, or record", 2846697367),
    ("auto_vacuum=2, root of the table is the pointer map / 2", "ok", 1522502910),
    ("auto_vacuum=2, root of the table is the pointer map / 3", "unsupported SQLite feature", 436621379),
    ("auto_vacuum=2, root of the table is the pointer map / 4", "unsupported SQLite feature", 436621379),
    ("auto_vacuum=2, root of the table is the pointer map / 5", "unsupported SQLite feature", 436621379),
    ("auto_vacuum=2, largest root 1 / 0", "ok", 4214676312),
    ("auto_vacuum=2, largest root 1 / 1", "ok", 404676921),
    ("auto_vacuum=2, largest root 1 / 2", "ok", 2133800910),
    ("auto_vacuum=2, largest root 1 / 3", "unsupported SQLite feature", 539594356),
    ("auto_vacuum=2, largest root 1 / 4", "unsupported SQLite feature", 539594356),
    ("auto_vacuum=2, largest root 1 / 5", "unsupported SQLite feature", 539594356),
    ("auto_vacuum=2, largest root is the pointer map / 0", "ok", 3678822408),
    ("auto_vacuum=2, largest root is the pointer map / 1", "ok", 1653015783),
    ("auto_vacuum=2, largest root is the pointer map / 2", "ok", 328884571),
    ("auto_vacuum=2, largest root is the pointer map / 3", "unsupported SQLite feature", 2694330724),
    ("auto_vacuum=2, largest root is the pointer map / 4", "unsupported SQLite feature", 2694330724),
    ("auto_vacuum=2, largest root is the pointer map / 5", "unsupported SQLite feature", 2694330724),
    ("auto_vacuum=2, largest root past the end / 0", "ok", 2103642477),
    ("auto_vacuum=2, largest root past the end / 1", "ok", 4038749471),
    ("auto_vacuum=2, largest root past the end / 2", "ok", 885949725),
    ("auto_vacuum=2, largest root past the end / 3", "unsupported SQLite feature", 3466353869),
    ("auto_vacuum=2, largest root past the end / 4", "unsupported SQLite feature", 3466353869),
    ("auto_vacuum=2, largest root past the end / 5", "unsupported SQLite feature", 3466353869),
    ("auto_vacuum=2, largest root 2^32-1 / 0", "ok", 3259459665),
    ("auto_vacuum=2, largest root 2^32-1 / 1", "ok", 1383171996),
    ("auto_vacuum=2, largest root 2^32-1 / 2", "ok", 2104997402),
    ("auto_vacuum=2, largest root 2^32-1 / 3", "unsupported SQLite feature", 2747583372),
    ("auto_vacuum=2, largest root 2^32-1 / 4", "unsupported SQLite feature", 2747583372),
    ("auto_vacuum=2, largest root 2^32-1 / 5", "unsupported SQLite feature", 2747583372),
    ("auto_vacuum=2, largest root 0 / 0", "ok", 950315910),
    ("auto_vacuum=2, largest root 0 / 1", "ok", 3808155515),
    ("auto_vacuum=2, largest root 0 / 2", "ok", 666385119),
    ("auto_vacuum=2, largest root 0 / 3", "unsupported SQLite feature", 1839114417),
    ("auto_vacuum=2, largest root 0 / 4", "unsupported SQLite feature", 1839114417),
    ("auto_vacuum=2, largest root 0 / 5", "unsupported SQLite feature", 1839114417),
    ("auto_vacuum=2, vacuum mode 2^32-1 / 0", "ok", 4013697313),
    ("auto_vacuum=2, vacuum mode 2^32-1 / 1", "ok", 4063118035),
    ("auto_vacuum=2, vacuum mode 2^32-1 / 2", "ok", 3042375239),
    ("auto_vacuum=2, vacuum mode 2^32-1 / 3", "unsupported SQLite feature", 4273765034),
    ("auto_vacuum=2, vacuum mode 2^32-1 / 4", "unsupported SQLite feature", 4273765034),
    ("auto_vacuum=2, vacuum mode 2^32-1 / 5", "unsupported SQLite feature", 4273765034),
    ("auto_vacuum=2, cut after the pointer map / 0", "unexpected end of file", 1287760283),
    ("auto_vacuum=2, cut after the pointer map / 1", "unexpected end of file", 1287760283),
    ("auto_vacuum=2, cut after the pointer map / 2", "unexpected end of file", 1287760283),
    ("auto_vacuum=2, cut after the pointer map / 3", "unexpected end of file", 1287760283),
    ("auto_vacuum=2, cut after the pointer map / 4", "unexpected end of file", 1287760283),
    ("auto_vacuum=2, cut after the pointer map / 5", "unexpected end of file", 1287760283),
    ("auto_vacuum=2, last page missing / 0", "unexpected end of file", 1116150523),
    ("auto_vacuum=2, last page missing / 1", "unexpected end of file", 1116150523),
    ("auto_vacuum=2, last page missing / 2", "unexpected end of file", 1116150523),
    ("auto_vacuum=2, last page missing / 3", "unexpected end of file", 1116150523),
    ("auto_vacuum=2, last page missing / 4", "unexpected end of file", 1116150523),
    ("auto_vacuum=2, last page missing / 5", "unexpected end of file", 1116150523),
    ("intact journal / 0", "ok", 477823142),
    ("intact journal / 1", "ok", 1324327632),
    ("empty journal / 0", "corrupt page, cell, or record", 122089296),
    ("empty journal / 1", "corrupt page, cell, or record", 122089296),
    ("half a journal header / 0", "unexpected end of file", 4022197210),
    ("half a journal header / 1", "unexpected end of file", 4022197210),
    ("journal cut in its sector / 0", "unexpected end of file", 4022197210),
    ("journal cut in its sector / 1", "unexpected end of file", 4022197210),
    ("journal header only / 0", "unexpected end of file", 4022197210),
    ("journal header only / 1", "unexpected end of file", 4022197210),
    ("half a journal record / 0", "unexpected end of file", 4022197210),
    ("half a journal record / 1", "unexpected end of file", 4022197210),
    ("last byte of the journal missing / 0", "unexpected end of file", 4022197210),
    ("last byte of the journal missing / 1", "unexpected end of file", 4022197210),
    ("zeroed journal header / 0", "corrupt page, cell, or record", 122089296),
    ("zeroed journal header / 1", "corrupt page, cell, or record", 122089296),
    ("unknown journal magic / 0", "unsupported SQLite feature", 587427978),
    ("unknown journal magic / 1", "unsupported SQLite feature", 587427978),
    ("journal of 0 records / 0", "unsupported SQLite feature", 587427978),
    ("journal of 0 records / 1", "unsupported SQLite feature", 587427978),
    ("journal one record short / 0", "unsupported SQLite feature", 587427978),
    ("journal one record short / 1", "unsupported SQLite feature", 587427978),
    ("journal one record over / 0", "unexpected end of file", 4022197210),
    ("journal one record over / 1", "unexpected end of file", 4022197210),
    ("journal of 2^32-2 records / 0", "unexpected end of file", 4022197210),
    ("journal of 2^32-2 records / 1", "unexpected end of file", 4022197210),
    ("journal of as many records as fit / 0", "ok", 477823142),
    ("journal of as many records as fit / 1", "ok", 1324327632),
    ("journal of as many records as fit, cut / 0", "unexpected end of file", 4022197210),
    ("journal of as many records as fit, cut / 1", "unexpected end of file", 4022197210),
    ("other nonce / 0", "corrupt page, cell, or record", 122089296),
    ("other nonce / 1", "corrupt page, cell, or record", 122089296),
    ("database of 0 pages before / 0", "corrupt page, cell, or record", 122089296),
    ("database of 0 pages before / 1", "corrupt page, cell, or record", 122089296),
    ("database of 1 page before / 0", "corrupt page, cell, or record", 122089296),
    ("database of 1 page before / 1", "corrupt page, cell, or record", 122089296),
    ("database one page longer before / 0", "corrupt page, cell, or record", 122089296),
    ("database one page longer before / 1", "corrupt page, cell, or record", 122089296),
    ("database of 2^32-1 pages before / 0", "corrupt page, cell, or record", 122089296),
    ("database of 2^32-1 pages before / 1", "corrupt page, cell, or record", 122089296),
    ("sector size 0 / 0", "corrupt page, cell, or record", 122089296),
    ("sector size 0 / 1", "corrupt page, cell, or record", 122089296),
    ("sector size 1 / 0", "corrupt page, cell, or record", 122089296),
    ("sector size 1 / 1", "corrupt page, cell, or record", 122089296),
    ("sector size 513 / 0", "corrupt page, cell, or record", 122089296),
    ("sector size 513 / 1", "corrupt page, cell, or record", 122089296),
    ("sector size 65536 / 0", "unexpected end of file", 4022197210),
    ("sector size 65536 / 1", "unexpected end of file", 4022197210),
    ("sector size 2^31 / 0", "corrupt page, cell, or record", 122089296),
    ("sector size 2^31 / 1", "corrupt page, cell, or record", 122089296),
    ("journal page size 0 / 0", "corrupt page, cell, or record", 122089296),
    ("journal page size 0 / 1", "corrupt page, cell, or record", 122089296),
    ("journal page size 1024 / 0", "corrupt page, cell, or record", 122089296),
    ("journal page size 1024 / 1", "corrupt page, cell, or record", 122089296),
    ("journal page size 2^31 / 0", "corrupt page, cell, or record", 122089296),
    ("journal page size 2^31 / 1", "corrupt page, cell, or record", 122089296),
    ("record of page 0 / 0", "corrupt page, cell, or record", 122089296),
    ("record of page 0 / 1", "corrupt page, cell, or record", 122089296),
    ("record of page 2^32-1 / 0", "corrupt page, cell, or record", 122089296),
    ("record of page 2^32-1 / 1", "corrupt page, cell, or record", 122089296),
    ("record past the old end / 0", "corrupt page, cell, or record", 122089296),
    ("record past the old end / 1", "corrupt page, cell, or record", 122089296),
    ("two records of one page / 0", "ok", 598099423),
    ("two records of one page / 1", "corrupt page, cell, or record", 122089296),
    ("bad record checksum / 0", "corrupt page, cell, or record", 122089296),
    ("bad record checksum / 1", "corrupt page, cell, or record", 122089296),
    ("journaled page 1 is not a database / 0", "not a SQLite 3 database", 1461259731),
    ("journaled page 1 is not a database / 1", "not a SQLite 3 database", 1461259731),
    ("journaled root is its own child / 0", "corrupt page, cell, or record", 122089296),
    ("journaled root is its own child / 1", "corrupt page, cell, or record", 122089296),
    ("second header after the records / 0", "unexpected end of file", 4022197210),
    ("second header after the records / 1", "unexpected end of file", 4022197210),
];

#[rustfmt::skip]
const SWEEP: &[(&str, &str, u32)] = &[
    ("sweep 0, 65536", "ok", 2457379843),
    ("sweep 1, 4096", "ok", 1929986275),
    ("sweep 2, 1024", "ok", 4148480407),
    ("sweep 3, 65536", "ok", 2856960564),
    ("sweep 4, 4096", "corrupt page, cell, or record", 725701864),
    ("sweep 5, 4096", "ok", 2851167935),
    ("sweep 6, 65536", "corrupt page, cell, or record", 3191886250),
    ("sweep 7, 65536", "ok", 3813438217),
    ("sweep 8, 1024", "ok", 3806586669),
    ("sweep 9, 65536", "unsupported SQLite feature", 2544742277),
    ("sweep 10, 4096", "ok", 2859507964),
    ("sweep 11, 65536", "corrupt page, cell, or record", 1992605229),
    ("sweep 12, 65536", "corrupt page, cell, or record", 3033789482),
    ("sweep 13, 4096", "corrupt page, cell, or record", 1966683214),
    ("sweep 14, 65536", "ok", 37620891),
    ("sweep 15, 1024", "ok", 2164525771),
    ("sweep 16, 65536", "ok", 1688188445),
    ("sweep 17, 65536", "ok", 4284680578),
    ("sweep 18, 65536", "ok", 457502110),
    ("sweep 19, 65536", "corrupt page, cell, or record", 3363256845),
    ("sweep 20, 65536", "corrupt page, cell, or record", 37066079),
    ("sweep 21, 65536", "ok", 2892390521),
    ("sweep 22, 65536", "corrupt page, cell, or record", 2486050282),
    ("sweep 23, 65536", "corrupt page, cell, or record", 2734054241),
    ("sweep 24, 65536", "ok", 3288649470),
    ("sweep 25, 4096", "ok", 52673422),
    ("sweep 26, 65536", "ok", 995226689),
    ("sweep 27, 4096", "unsupported SQLite feature", 600444508),
    ("sweep 28, 65536", "ok", 556660924),
    ("sweep 29, 65536", "ok", 3040210011),
    ("sweep 30, 65536", "ok", 1888669794),
    ("sweep 31, 1024", "ok", 4284367389),
    ("sweep 32, 4096", "corrupt page, cell, or record", 452323903),
    ("sweep 33, 65536", "corrupt page, cell, or record", 3058843278),
    ("sweep 34, 4096", "corrupt page, cell, or record", 405921544),
    ("sweep 35, 65536", "corrupt page, cell, or record", 2442620540),
    ("sweep 36, 65536", "corrupt page, cell, or record", 1240137689),
    ("sweep 37, 4096", "ok", 1122098390),
    ("sweep 38, 65536", "ok", 2207053940),
    ("sweep 39, 4096", "ok", 52673422),
    ("sweep 40, 65536", "corrupt page, cell, or record", 3919894247),
    ("sweep 41, 65536", "ok", 233084320),
    ("sweep 42, 65536", "ok", 1888669794),
    ("sweep 43, 4096", "ok", 1837618474),
    ("sweep 44, 65536", "ok", 2371818450),
    ("sweep 45, 65536", "corrupt page, cell, or record", 1928455738),
    ("sweep 46, 65536", "ok", 2486889037),
    ("sweep 47, 65536", "ok", 3944876776),
    ("sweep 48, 65536", "corrupt page, cell, or record", 3503326431),
    ("sweep 49, 4096", "corrupt page, cell, or record", 2148735118),
    ("sweep 50, 4096", "ok", 2319814560),
    ("sweep 51, 4096", "ok", 3794375763),
    ("sweep 52, 65536", "corrupt page, cell, or record", 4277798870),
    ("sweep 53, 65536", "ok", 1599428563),
    ("sweep 54, 4096", "ok", 3984583158),
    ("sweep 55, 65536", "corrupt page, cell, or record", 1610114649),
    ("sweep 56, 65536", "ok", 2089218660),
    ("sweep 57, 65536", "ok", 709469986),
    ("sweep 58, 65536", "corrupt page, cell, or record", 1428949360),
    ("sweep 59, 65536", "ok", 2969355203),
    ("sweep 60, 4096", "ok", 1724821877),
    ("sweep 61, 4096", "ok", 1299956904),
    ("sweep 62, 65536", "ok", 3107675600),
    ("sweep 63, 65536", "corrupt page, cell, or record", 3844543511),
    ("sweep 64, 65536", "ok", 1289177023),
    ("sweep 65, 1024", "ok", 4148480407),
    ("sweep 66, 65536", "corrupt page, cell, or record", 1648441729),
    ("sweep 67, 4096", "unexpected end of file", 3159737950),
    ("sweep 68, 65536", "corrupt page, cell, or record", 3149464211),
    ("sweep 69, 1024", "ok", 3486841188),
    ("sweep 70, 65536", "ok", 4288269423),
    ("sweep 71, 65536", "corrupt page, cell, or record", 1442297352),
    ("sweep 72, 65536", "corrupt page, cell, or record", 1141307323),
    ("sweep 73, 1024", "ok", 2688963814),
    ("sweep 74, 1024", "ok", 3116028378),
    ("sweep 75, 65536", "ok", 844628796),
    ("sweep 76, 1024", "ok", 332276214),
    ("sweep 77, 4096", "ok", 3102098538),
    ("sweep 78, 65536", "corrupt page, cell, or record", 160786422),
    ("sweep 79, 65536", "corrupt page, cell, or record", 17373267),
    ("sweep 80, 65536", "ok", 3297803091),
    ("sweep 81, 4096", "ok", 2601626956),
    ("sweep 82, 65536", "ok", 3890072522),
    ("sweep 83, 65536", "corrupt page, cell, or record", 2517977048),
    ("sweep 84, 65536", "unexpected end of file", 2209964144),
    ("sweep 85, 65536", "ok", 273366719),
    ("sweep 86, 65536", "corrupt page, cell, or record", 1290521040),
    ("sweep 87, 4096", "corrupt page, cell, or record", 818693485),
    ("sweep 88, 65536", "corrupt page, cell, or record", 3603878618),
    ("sweep 89, 4096", "ok", 1063871685),
    ("sweep 90, 1024", "ok", 2216469499),
    ("sweep 91, 65536", "ok", 2897394851),
    ("sweep 92, 65536", "corrupt page, cell, or record", 15479091),
    ("sweep 93, 65536", "corrupt page, cell, or record", 2685792762),
    ("sweep 94, 65536", "ok", 1629402399),
    ("sweep 95, 65536", "ok", 1336360445),
    ("sweep 96, 65536", "corrupt page, cell, or record", 332128443),
    ("sweep 97, 65536", "corrupt page, cell, or record", 1644675253),
    ("sweep 98, 4096", "unsupported SQLite feature", 18840972),
    ("sweep 99, 65536", "ok", 1839237591),
    ("sweep 100, 4096", "ok", 4181918258),
    ("sweep 101, 65536", "ok", 2017745671),
    ("sweep 102, 65536", "ok", 1118781888),
    ("sweep 103, 1024", "corrupt page, cell, or record", 3402385295),
    ("sweep 104, 4096", "ok", 1285346036),
    ("sweep 105, 65536", "ok", 1036310926),
    ("sweep 106, 1024", "ok", 275381821),
    ("sweep 107, 4096", "ok", 312302004),
    ("sweep 108, 65536", "ok", 3501289404),
    ("sweep 109, 4096", "corrupt page, cell, or record", 2894505733),
    ("sweep 110, 1024", "ok", 1577356948),
    ("sweep 111, 4096", "ok", 2486584895),
    ("sweep 112, 1024", "corrupt page, cell, or record", 1370272125),
    ("sweep 113, 4096", "corrupt page, cell, or record", 1870241705),
    ("sweep 114, 4096", "corrupt page, cell, or record", 3008027393),
    ("sweep 115, 4096", "corrupt page, cell, or record", 1608741569),
    ("sweep 116, 65536", "corrupt page, cell, or record", 293562964),
    ("sweep 117, 65536", "ok", 1591334096),
    ("sweep 118, 4096", "ok", 65027722),
    ("sweep 119, 4096", "corrupt page, cell, or record", 571417797),
    ("sweep 120, 65536", "corrupt page, cell, or record", 2402249081),
    ("sweep 121, 4096", "ok", 3145885868),
    ("sweep 122, 1024", "ok", 733049157),
    ("sweep 123, 4096", "ok", 1667984218),
    ("sweep 124, 65536", "corrupt page, cell, or record", 296740375),
    ("sweep 125, 65536", "corrupt page, cell, or record", 4169905152),
    ("sweep 126, 4096", "corrupt page, cell, or record", 3236004041),
    ("sweep 127, 65536", "ok", 3299618133),
    ("sweep 128, 1024", "ok", 3449156006),
    ("sweep 129, 65536", "ok", 91491334),
    ("sweep 130, 65536", "corrupt page, cell, or record", 2416263263),
    ("sweep 131, 65536", "unsupported SQLite feature", 1542782570),
    ("sweep 132, 65536", "corrupt page, cell, or record", 1607715589),
    ("sweep 133, 65536", "ok", 403640231),
    ("sweep 134, 65536", "ok", 3552229022),
    ("sweep 135, 1024", "ok", 2660534523),
    ("sweep 136, 65536", "corrupt page, cell, or record", 2782226482),
    ("sweep 137, 65536", "corrupt page, cell, or record", 1400281832),
    ("sweep 138, 65536", "corrupt page, cell, or record", 1652191105),
    ("sweep 139, 4096", "ok", 2553701221),
    ("sweep 140, 65536", "corrupt page, cell, or record", 1023422196),
    ("sweep 141, 4096", "ok", 2109538213),
    ("sweep 142, 4096", "ok", 2480600474),
    ("sweep 143, 65536", "corrupt page, cell, or record", 1261983697),
    ("sweep 144, 65536", "ok", 2870527788),
    ("sweep 145, 65536", "unexpected end of file", 2391348932),
    ("sweep 146, 4096", "corrupt page, cell, or record", 2936949355),
    ("sweep 147, 65536", "corrupt page, cell, or record", 4167163330),
    ("sweep 148, 65536", "corrupt page, cell, or record", 3985917189),
    ("sweep 149, 65536", "corrupt page, cell, or record", 582669928),
    ("sweep 150, 1024", "corrupt page, cell, or record", 3142002719),
    ("sweep 151, 4096", "ok", 285946614),
    ("sweep 152, 4096", "unexpected end of file", 1611511547),
    ("sweep 153, 1024", "ok", 2167049659),
    ("sweep 154, 65536", "corrupt page, cell, or record", 1311041431),
    ("sweep 155, 65536", "corrupt page, cell, or record", 3220382587),
    ("sweep 156, 65536", "ok", 710092192),
    ("sweep 157, 1024", "ok", 889603537),
    ("sweep 158, 4096", "unexpected end of file", 160713217),
    ("sweep 159, 4096", "ok", 1203361755),
    ("sweep 160, 4096", "corrupt page, cell, or record", 779803635),
    ("sweep 161, 65536", "ok", 1888669794),
    ("sweep 162, 65536", "corrupt page, cell, or record", 2641637282),
    ("sweep 163, 4096", "ok", 4182479668),
    ("sweep 164, 4096", "corrupt page, cell, or record", 100475060),
    ("sweep 165, 65536", "ok", 1888669794),
    ("sweep 166, 4096", "ok", 1899543391),
    ("sweep 167, 65536", "corrupt page, cell, or record", 2293481015),
    ("sweep 168, 65536", "ok", 3115507061),
    ("sweep 169, 1024", "ok", 2912935745),
    ("sweep 170, 4096", "ok", 257341805),
    ("sweep 171, 1024", "corrupt page, cell, or record", 3508097113),
    ("sweep 172, 4096", "ok", 1470334540),
    ("sweep 173, 4096", "ok", 2857326706),
    ("sweep 174, 65536", "unsupported SQLite feature", 1157957046),
    ("sweep 175, 1024", "ok", 2350369521),
    ("sweep 176, 1024", "ok", 3246842365),
    ("sweep 177, 65536", "corrupt page, cell, or record", 208305834),
    ("sweep 178, 4096", "ok", 3519967876),
    ("sweep 179, 1024", "ok", 330746971),
    ("sweep 180, 4096", "ok", 3325629746),
    ("sweep 181, 4096", "ok", 2410462121),
    ("sweep 182, 4096", "ok", 3502210484),
    ("sweep 183, 1024", "corrupt page, cell, or record", 3414355787),
    ("sweep 184, 65536", "ok", 108785499),
    ("sweep 185, 65536", "ok", 2500494296),
    ("sweep 186, 4096", "corrupt page, cell, or record", 1894429974),
    ("sweep 187, 4096", "ok", 52673422),
    ("sweep 188, 4096", "corrupt page, cell, or record", 246281777),
    ("sweep 189, 1024", "ok", 3021149038),
    ("sweep 190, 4096", "ok", 789678155),
    ("sweep 191, 1024", "ok", 1838161569),
    ("sweep 192, 65536", "corrupt page, cell, or record", 2894083767),
    ("sweep 193, 1024", "corrupt page, cell, or record", 2993202394),
    ("sweep 194, 65536", "ok", 1060921),
    ("sweep 195, 1024", "ok", 1768905460),
    ("sweep 196, 65536", "ok", 1888669794),
    ("sweep 197, 65536", "ok", 3479540153),
    ("sweep 198, 65536", "ok", 288103694),
    ("sweep 199, 1024", "ok", 769865832),
    ("sweep 200, 65536", "ok", 2081093757),
    ("sweep 201, 1024", "ok", 350814219),
    ("sweep 202, 65536", "corrupt page, cell, or record", 626892737),
    ("sweep 203, 65536", "ok", 538092420),
    ("sweep 204, 4096", "ok", 1151696424),
    ("sweep 205, 4096", "corrupt page, cell, or record", 3368826536),
    ("sweep 206, 65536", "ok", 2386540097),
    ("sweep 207, 1024", "ok", 2483541486),
    ("sweep 208, 65536", "corrupt page, cell, or record", 4147811561),
    ("sweep 209, 4096", "ok", 1107297160),
    ("sweep 210, 65536", "ok", 126236980),
    ("sweep 211, 65536", "ok", 2422016974),
    ("sweep 212, 1024", "corrupt page, cell, or record", 1697386954),
    ("sweep 213, 1024", "corrupt page, cell, or record", 338359543),
    ("sweep 214, 65536", "ok", 2356717719),
    ("sweep 215, 4096", "corrupt page, cell, or record", 2732104030),
    ("sweep 216, 1024", "ok", 4148480407),
    ("sweep 217, 65536", "ok", 1888669794),
    ("sweep 218, 65536", "corrupt page, cell, or record", 2384577698),
    ("sweep 219, 65536", "ok", 2436502623),
    ("sweep 220, 4096", "ok", 2902190049),
    ("sweep 221, 65536", "ok", 3185845586),
    ("sweep 222, 65536", "corrupt page, cell, or record", 2075903406),
    ("sweep 223, 65536", "corrupt page, cell, or record", 4096734610),
    ("sweep 224, 1024", "corrupt page, cell, or record", 2242119891),
    ("sweep 225, 65536", "ok", 293340074),
    ("sweep 226, 1024", "ok", 3853483838),
    ("sweep 227, 4096", "corrupt page, cell, or record", 2260401573),
    ("sweep 228, 4096", "ok", 2347101626),
    ("sweep 229, 4096", "ok", 3913137044),
    ("sweep 230, 4096", "corrupt page, cell, or record", 3322250622),
    ("sweep 231, 4096", "ok", 3293915451),
    ("sweep 232, 4096", "ok", 3399230464),
    ("sweep 233, 1024", "corrupt page, cell, or record", 1674383505),
    ("sweep 234, 1024", "ok", 3355383167),
    ("sweep 235, 1024", "ok", 2773204547),
    ("sweep 236, 65536", "corrupt page, cell, or record", 2607101209),
    ("sweep 237, 4096", "corrupt page, cell, or record", 1158869927),
    ("sweep 238, 1024", "ok", 3246842365),
    ("sweep 239, 65536", "corrupt page, cell, or record", 3754105708),
    ("sweep 240, 65536", "ok", 2239270231),
    ("sweep 241, 65536", "ok", 1100273350),
    ("sweep 242, 65536", "ok", 454310699),
    ("sweep 243, 4096", "ok", 3255168191),
    ("sweep 244, 4096", "corrupt page, cell, or record", 464390902),
    ("sweep 245, 4096", "unsupported SQLite feature", 2876193756),
    ("sweep 246, 4096", "ok", 1151696424),
    ("sweep 247, 1024", "ok", 4148480407),
    ("sweep 248, 4096", "ok", 52673422),
    ("sweep 249, 65536", "corrupt page, cell, or record", 1818608560),
    ("sweep 250, 65536", "ok", 1771649866),
    ("sweep 251, 65536", "corrupt page, cell, or record", 2120036035),
    ("sweep 252, 4096", "ok", 3984583158),
    ("sweep 253, 65536", "corrupt page, cell, or record", 4134713348),
    ("sweep 254, 4096", "ok", 2530256168),
    ("sweep 255, 65536", "ok", 3518476372),
    ("sweep 256, 65536", "corrupt page, cell, or record", 2062543519),
    ("sweep 257, 65536", "ok", 814686011),
    ("sweep 258, 65536", "ok", 1267654334),
    ("sweep 259, 65536", "corrupt page, cell, or record", 2593445129),
    ("sweep 260, 1024", "ok", 1191571036),
    ("sweep 261, 65536", "ok", 337384580),
    ("sweep 262, 4096", "ok", 348135250),
    ("sweep 263, 4096", "corrupt page, cell, or record", 1204891355),
    ("sweep 264, 65536", "ok", 2894729231),
    ("sweep 265, 1024", "ok", 2550877132),
    ("sweep 266, 4096", "ok", 52673422),
    ("sweep 267, 1024", "ok", 1652298376),
    ("sweep 268, 65536", "ok", 1978254430),
    ("sweep 269, 65536", "ok", 3550438068),
    ("sweep 270, 65536", "corrupt page, cell, or record", 1439092128),
    ("sweep 271, 4096", "corrupt page, cell, or record", 2923599521),
    ("sweep 272, 4096", "ok", 111655767),
    ("sweep 273, 65536", "corrupt page, cell, or record", 3152906432),
    ("sweep 274, 1024", "corrupt page, cell, or record", 132521515),
    ("sweep 275, 65536", "ok", 501695489),
    ("sweep 276, 65536", "corrupt page, cell, or record", 384314749),
    ("sweep 277, 4096", "ok", 1679782725),
    ("sweep 278, 65536", "corrupt page, cell, or record", 2394666676),
    ("sweep 279, 65536", "corrupt page, cell, or record", 1510136506),
    ("sweep 280, 65536", "ok", 2250832081),
    ("sweep 281, 65536", "corrupt page, cell, or record", 2855690506),
    ("sweep 282, 65536", "corrupt page, cell, or record", 2273635796),
    ("sweep 283, 4096", "corrupt page, cell, or record", 1812812010),
    ("sweep 284, 4096", "corrupt page, cell, or record", 1072347923),
    ("sweep 285, 65536", "corrupt page, cell, or record", 3044388948),
    ("sweep 286, 65536", "corrupt page, cell, or record", 696845621),
    ("sweep 287, 65536", "ok", 2843406677),
    ("sweep 288, 65536", "unsupported SQLite feature", 1289415846),
    ("sweep 289, 65536", "ok", 2416794249),
    ("sweep 290, 1024", "corrupt page, cell, or record", 2879534312),
    ("sweep 291, 65536", "unexpected end of file", 1809470615),
    ("sweep 292, 4096", "corrupt page, cell, or record", 1986760043),
    ("sweep 293, 65536", "ok", 1518318885),
    ("sweep 294, 65536", "corrupt page, cell, or record", 1506415715),
    ("sweep 295, 65536", "ok", 471894900),
    ("sweep 296, 4096", "corrupt page, cell, or record", 1271203565),
    ("sweep 297, 1024", "ok", 1600932238),
    ("sweep 298, 1024", "ok", 4148480407),
    ("sweep 299, 4096", "ok", 777335072),
];
