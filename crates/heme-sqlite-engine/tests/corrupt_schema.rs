//! Damaged and hostile schemas, statements and function arguments. None of them may stop the
//! process, run without end, or take memory without bound. The expected answers are those of
//! Blood's `bsqlite`, except where a comment says that Blood stops there.
use heme_sqlite_engine::*;

const PAGE: usize = 65_536;

fn varint(mut n: u64, out: &mut Vec<u8>) {
    assert!(n < 1 << 56);
    let mut groups = vec![(n & 0x7f) as u8];
    while n > 0x7f {
        n >>= 7;
        groups.push((n & 0x7f) as u8 | 0x80);
    }
    out.extend(groups.iter().rev());
}

/// A record of values as SQLite stores them.
fn record(values: &[OwnedVal]) -> Vec<u8> {
    let (mut types, mut body) = (Vec::new(), Vec::new());
    for v in values {
        match v {
            OwnedVal::Null => varint(0, &mut types),
            OwnedVal::Int(n) => {
                varint(6, &mut types);
                body.extend(n.to_be_bytes());
            }
            OwnedVal::Real(x) => {
                varint(7, &mut types);
                body.extend(x.to_be_bytes());
            }
            OwnedVal::Text(b) => {
                varint(13 + 2 * b.len() as u64, &mut types);
                body.extend(b.iter());
            }
            OwnedVal::Blob(b) => {
                varint(12 + 2 * b.len() as u64, &mut types);
                body.extend(b.iter());
            }
        }
    }
    let size = types.len() + 1;
    assert!(size < 128);
    [vec![size as u8], types, body].concat()
}

/// Builds the pages of a database by hand, so that a schema can say anything.
struct Image(Vec<u8>);

impl Image {
    fn page(&mut self) -> usize {
        self.0.resize(self.0.len() + PAGE, 0);
        self.0.len() / PAGE
    }

    /// Fills page `number` as the leaf of a table with rowids from 1 on.
    fn table(&mut self, number: usize, rows: &[Vec<OwnedVal>]) {
        let start = (number - 1) * PAGE;
        let header = start + if number == 1 { 100 } else { 0 };
        let mut end = PAGE;
        for (i, row) in rows.iter().enumerate() {
            let payload = record(row);
            let mut cell = Vec::new();
            varint(payload.len() as u64, &mut cell);
            varint(i as u64 + 1, &mut cell);
            let local = local_payload_size(PayloadKind::Table, payload.len() as u64, PAGE as u64);
            let (near, far) = payload.split_at(local as usize);
            cell.extend(near);
            let chunks: Vec<&[u8]> = far.chunks(PAGE - 4).collect();
            let first = self.0.len() / PAGE + 1;
            for (k, chunk) in chunks.iter().enumerate() {
                let next = if k + 1 < chunks.len() {
                    first + k + 1
                } else {
                    0
                };
                let at = (self.page() - 1) * PAGE;
                self.0[at..at + 4].copy_from_slice(&(next as u32).to_be_bytes());
                self.0[at + 4..at + 4 + chunk.len()].copy_from_slice(chunk);
            }
            if !chunks.is_empty() {
                cell.extend((first as u32).to_be_bytes());
            }
            end -= cell.len();
            self.0[start + end..start + end + cell.len()].copy_from_slice(&cell);
            let slot = header + 8 + 2 * i;
            assert!(slot + 2 <= start + end, "too much for one page");
            self.0[slot..slot + 2].copy_from_slice(&(end as u16).to_be_bytes());
        }
        self.0[header] = 13;
        self.0[header + 3..header + 5].copy_from_slice(&(rows.len() as u16).to_be_bytes());
        self.0[header + 5..header + 7].copy_from_slice(&(end as u16).to_be_bytes());
    }
}

fn text(s: &str) -> OwnedVal {
    OwnedVal::Text(s.as_bytes().to_vec())
}

fn line(kind: &str, name: &str, root: i64, sql: &str) -> Vec<OwnedVal> {
    vec![
        text(kind),
        text(name),
        text(if kind == "index" { "t" } else { name }),
        OwnedVal::Int(root),
        text(sql),
    ]
}

/// A database with these rows in `sqlite_schema`, and a table on page 2 with one row of one 1.
fn database(schema: &[Vec<OwnedVal>]) -> Vec<u8> {
    let mut image = Image(Vec::new());
    image.page();
    image.page();
    image.table(1, schema);
    image.table(2, &[vec![OwnedVal::Int(1)]]);
    let mut b = image.0;
    b[..16].copy_from_slice(b"SQLite format 3\0");
    b[16..24].copy_from_slice(&[0, 1, 1, 1, 0, 64, 32, 32]);
    b[27] = 1; // change counter
    let pages = (b.len() / PAGE) as u32;
    b[28..32].copy_from_slice(&pages.to_be_bytes());
    b[43] = 1; // schema cookie
    b[47] = 4; // schema format
    b[59] = 1; // UTF-8
    b[95] = 1; // the change counter that the page count belongs to
    b
}

/// The rows as text, or the error.
fn query_in(db: &mut Database, sql: &str) -> Result<String, Error> {
    let rows = db.query(sql)?;
    let mut out = String::new();
    for r in 0..rows.len() {
        for c in 0.. {
            let Some(v) = rows.cell(r, c) else { break };
            if c > 0 {
                out.push('|');
            }
            out.push_str(&match v {
                OwnedVal::Null => String::new(),
                OwnedVal::Int(n) => n.to_string(),
                OwnedVal::Real(x) => format!("{x:?}"),
                OwnedVal::Text(b) | OwnedVal::Blob(b) => String::from_utf8_lossy(b).into_owned(),
            });
        }
        out.push('\n');
    }
    Ok(out)
}

fn query(image: &[u8], sql: &str) -> Result<String, Error> {
    let mut db = Database::open_memory(image, Access::Reader)?;
    let result = query_in(&mut db, sql);
    db.close();
    result
}

/// The answer to `sql` without any table.
fn answer(sql: &str) -> Result<String, Error> {
    query(
        &database(&[line("table", "t", 2, "CREATE TABLE t(a)")]),
        sql,
    )
}

fn ok(text: &str) -> Result<String, Error> {
    Ok(text.to_string())
}

/// `CREATE TABLE t` with a chain of virtual columns, each made of the one before.
fn chain(count: usize, backwards: bool, step: impl Fn(&str) -> String) -> String {
    let column = |i: usize| {
        let before = match i {
            0 => "a".to_string(),
            _ => format!("g{}", i - 1),
        };
        format!("g{i} AS ({})", step(&before))
    };
    let mut columns: Vec<String> = (0..count).map(column).collect();
    if backwards {
        columns.reverse();
    }
    format!("CREATE TABLE t(a,{})", columns.join(","))
}

#[test]
fn the_built_image_is_a_valid_database() {
    let schema = [
        line("table", "t", 2, "CREATE TABLE t(a)"),
        line("view", "v", 0, "CREATE VIEW v AS SELECT a+1 AS b FROM t"),
    ];
    let image = database(&schema);
    assert_eq!(query(&image, "SELECT b FROM v"), ok("2\n"));
    assert_eq!(query(&image, "PRAGMA integrity_check"), ok("ok\n"));
}

/// Blood needs a stack level for each column and is killed at about 2,000 of them.
///
/// The chain written backwards is shorter: as in Blood, finding the order of its columns takes time
/// that grows with the cube of their number. The depth of the stack depends only on how many
/// columns read each other, not on the order they are written in, so the first chain covers it.
#[test]
fn a_long_chain_of_virtual_columns_does_not_exhaust_the_stack() {
    for (count, backwards) in [(1998, false), (400, true)] {
        let sql = chain(count, backwards, |g| format!("{g}+1"));
        let image = database(&[line("table", "t", 2, &sql)]);
        let (last, value) = (count - 1, count + 1);
        let read = query(&image, &format!("SELECT g{last} FROM t"));
        assert_eq!(read, ok(&format!("{value}\n")));
        let filtered = query(&image, &format!("SELECT a FROM t WHERE g{last}={value}"));
        assert_eq!(filtered, ok("1\n"));
    }
}

/// Where even the large stack ends, the chain is refused. Blood is killed here. How much stack a level
/// takes depends on the processor and the build, so both answers are right; a test of
/// `src/sql/nested.rs` makes sure that the end is noticed.
#[test]
fn a_chain_of_deep_virtual_columns_is_answered_or_refused() {
    let step = |g: &str| format!("{}{g}+1{}", "abs(".repeat(80), ")".repeat(80));
    let sql = chain(1998, false, step);
    let image = database(&[line("table", "t", 2, &sql)]);
    assert_eq!(query(&image, "SELECT a FROM t"), ok("1\n"));
    assert_eq!(query(&image, "SELECT g9 FROM t"), ok("11\n"));
    let whole = query(&image, "SELECT g1997 FROM t");
    let refused = matches!(whole, Err(Error::ResourceLimit));
    assert!(refused || whole == ok("1999\n"), "{whole:?}");
}

/// Read as written, the last of these columns needs 2^60 additions.
#[test]
fn columns_that_read_the_one_before_twice_are_computed_once() {
    let sql = chain(60, false, |g| format!("({g}+{g})/2+1"));
    let image = database(&[line("table", "t", 2, &sql)]);
    assert_eq!(query(&image, "SELECT g59 FROM t"), ok("61\n"));
    // What is kept belongs to one row and one table.
    let twice = "SELECT x.g59, y.g58 FROM t x, t y";
    assert_eq!(query(&image, twice), ok("61|60\n"));
}

/// Only the branch that is taken is computed, however long the chain is.
#[test]
fn a_chain_of_virtual_columns_stays_lazy() {
    let sql = chain(400, false, |g| {
        format!("CASE WHEN a=1 THEN {g}+1 ELSE abs(-9223372036854775808) END")
    });
    let image = database(&[line("table", "t", 2, &sql)]);
    assert_eq!(query(&image, "SELECT g399 FROM t"), ok("401\n"));
}

#[test]
fn virtual_columns_that_read_each_other_are_refused() {
    for sql in [
        "CREATE TABLE t(a, b AS (c), c AS (b))",
        "CREATE TABLE t(a, b AS (b))",
        "CREATE TABLE t(a, b AS (c+1), c AS (d||''), d AS (abs(b)))",
    ] {
        let image = database(&[line("table", "t", 2, sql)]);
        assert!(query(&image, "SELECT a FROM t").is_err(), "{sql}");
    }
}

#[test]
fn views_in_a_circle_are_refused() {
    let schema = [
        line("table", "t", 2, "CREATE TABLE t(a)"),
        line("view", "v", 0, "CREATE VIEW v AS SELECT * FROM w"),
        line("view", "w", 0, "CREATE VIEW w AS SELECT * FROM v"),
        line("view", "x", 0, "CREATE VIEW x AS SELECT * FROM x"),
    ];
    let image = database(&schema);
    for sql in ["SELECT * FROM v", "SELECT * FROM x", "PRAGMA table_info(w)"] {
        let result = query(&image, sql);
        assert!(matches!(result, Err(Error::Unsupported)), "{result:?}");
    }
    assert_eq!(query(&image, "SELECT * FROM t"), ok("1\n"));
}

#[test]
fn rows_of_the_schema_with_values_of_the_wrong_kind_are_errors() {
    let good = || line("table", "t", 2, "CREATE TABLE t(a)");
    let odd = [
        OwnedVal::Null,
        OwnedVal::Int(-1),
        OwnedVal::Int(i64::MAX),
        OwnedVal::Real(1e300),
        OwnedVal::Blob(vec![0xff, 0]),
        OwnedVal::Text(vec![0xff, 0xfe]),
        text(""),
    ];
    for column in 0..5 {
        for value in &odd {
            let mut row = good();
            row[column] = value.clone();
            let image = database(&[row]);
            for sql in [
                "SELECT * FROM t",
                "SELECT count(*) FROM sqlite_schema",
                "PRAGMA table_info(t)",
                "PRAGMA integrity_check",
            ] {
                // Any answer but a crash is fine; Blood's were compared outside this test.
                let _ = query(&image, sql);
            }
        }
        let image = database(&[good()[..column].to_vec()]);
        let short = query(&image, "SELECT * FROM t");
        assert!(short.is_err(), "{column}: {short:?}");
    }
}

/// The nine bytes of a varint that holds any number, and a rowid of 1 after them.
fn long_varint(n: u64) -> [u8; 10] {
    let mut b = [0x80; 10];
    for (i, group) in b[..8].iter_mut().enumerate() {
        *group |= (n >> (8 + 7 * (7 - i))) as u8 & 0x7f;
    }
    b[8] = n as u8;
    b[9] = 1;
    b
}

/// The length of a record comes from the file, and later code adds to it and multiplies with it.
/// Blood refuses what does not fit before that, so nothing overflows. The answers are Blood's;
/// with `BSQLITE` set to its program they are compared with it again.
#[test]
fn records_that_claim_a_huge_length_are_refused_as_blood_does() {
    let blood = std::env::var("BSQLITE").ok();
    let sql = format!("CREATE TABLE t(a /*{}*/)", "x".repeat(40_000));
    let plain = {
        let mut image = Image(Vec::new());
        image.page();
        image.page();
        image.table(2, &[vec![text(&"y".repeat(40_000))]]);
        let mut whole = database(&[line("table", "t", 2, &sql)]);
        whole[PAGE..].copy_from_slice(&image.0[PAGE..]);
        whole
    };
    assert_eq!(query(&plain, "SELECT length(a) FROM t"), ok("40000\n"));
    let corrupt = "corrupt page, cell, or record";
    let mut lengths: Vec<(u64, &str)> = (0..200).map(|k| (u64::MAX - k, corrupt)).collect();
    lengths.extend([
        (1 << 63, corrupt),
        ((1 << 63) - 1, corrupt),
        (1 << 40, corrupt),
        (1 << 32, corrupt),
        (1 << 31, corrupt),
    ]);
    for page in [1, 2] {
        // The only cell of the page.
        let header = (page - 1) * PAGE + if page == 1 { 100 } else { 0 };
        let slot = &plain[header + 8..header + 10];
        let cell = (page - 1) * PAGE + usize::from(u16::from_be_bytes([slot[0], slot[1]]));
        for &(length, want) in &lengths {
            let mut image = plain.clone();
            image[cell..cell + 10].copy_from_slice(&long_varint(length));
            let sql = "SELECT length(a) FROM t";
            let got = query(&image, sql).map_err(|e| error_text(e).to_string());
            assert_eq!(
                got,
                Err(want.to_string()),
                "page {page}, length {length:#x}"
            );
            if let Some(program) = &blood {
                let name = format!("heme-huge-length-{}.db", std::process::id());
                let db = std::env::temp_dir().join(name);
                std::fs::write(&db, &image).unwrap();
                let out = std::process::Command::new(program)
                    .args([db.as_os_str(), sql.as_ref()])
                    .output()
                    .unwrap();
                std::fs::remove_file(&db).unwrap();
                let said = String::from_utf8_lossy(&out.stderr);
                assert_eq!(said.trim(), format!("bsqlite: {want}"), "{length:#x}");
                assert_eq!(out.status.code(), Some(1));
            }
        }
    }
}

/// Every prefix of these statements, and every statement with one byte replaced.
#[test]
fn damaged_definitions_never_panic() {
    let definitions = [
        "CREATE TABLE t(a INTEGER PRIMARY KEY AUTOINCREMENT, b TEXT DEFAULT ('x'||1) COLLATE \
         NOCASE, c AS (a+1) STORED, CHECK(b<>''), UNIQUE(b DESC), FOREIGN KEY(b) REFERENCES \
         u(x) ON DELETE SET NULL DEFERRABLE) STRICT, WITHOUT ROWID",
        "CREATE UNIQUE INDEX i ON t(lower(a) COLLATE nocase DESC, 1.5e3) WHERE a IS NOT x'00'",
        "CREATE VIEW v(p,q) AS WITH r(n) AS (VALUES(1)) SELECT n, sum(n) OVER (ORDER BY n) FROM r",
        "CREATE TRIGGER g AFTER UPDATE OF a ON t WHEN new.a>1 BEGIN DELETE FROM t WHERE a=1; END",
        "CREATE VIRTUAL TABLE f USING fts5(a, tokenize='porter', content='')",
    ];
    let bytes = b"'\"`[](),;-/*.\0\xff 1x";
    for (i, sql) in definitions.iter().enumerate() {
        let kind = ["table", "index", "view", "trigger", "table"][i];
        let mut damaged: Vec<Vec<u8>> = Vec::new();
        for cut in 0..sql.len() {
            damaged.push(sql.as_bytes()[..cut].to_vec());
            let mut other = sql.as_bytes().to_vec();
            other[cut] = bytes[cut % bytes.len()];
            damaged.push(other);
        }
        for sql in damaged {
            let mut row = line(kind, ["t", "i", "v", "g", "f"][i], 2, "");
            if matches!(i, 2..) {
                row[3] = OwnedVal::Int(0);
            }
            row[4] = OwnedVal::Text(sql);
            let mut schema = vec![row];
            if i > 0 {
                schema.insert(0, line("table", "t", 2, "CREATE TABLE t(a)"));
            }
            let image = database(&schema);
            let _ = query(&image, "SELECT * FROM t");
            let _ = query(&image, "PRAGMA integrity_check");
        }
    }
}

#[test]
fn deep_statements_are_refused_or_answered_like_shallow_ones() {
    let around = |open: &str, core: &str, close: &str, n: usize| {
        format!("SELECT {}{core}{}", open.repeat(n), close.repeat(n))
    };
    for n in [10, 95, 96, 97, 1_000, 30_000] {
        for (open, core, close) in [
            ("(", "1", ")"),
            ("- ", "1", ""),
            ("NOT ", "1", ""),
            ("abs(", "1", ")"),
            ("(SELECT ", "1", ")"),
            ("CASE WHEN 1 THEN ", "1", " END"),
            ("CAST(", "1", " AS TEXT)"),
            ("1 IN (SELECT ", "1", ")"),
            ("1+", "1", ""),
            ("'a'||", "''", ""),
        ] {
            let result = answer(&around(open, core, close, n));
            if n == 10 {
                assert!(result.is_ok(), "{open}: {result:?}");
            }
            if n == 30_000 {
                assert!(result.is_err(), "{open}");
            }
        }
    }
}

#[test]
fn statements_at_the_size_limit_are_answered_and_longer_ones_refused() {
    let limit = MAX_SQL_BYTES as usize;
    let padded = |n: usize| format!("SELECT 1{}", " ".repeat(n - 8));
    assert_eq!(answer(&padded(limit)), ok("1\n"));
    let long = answer(&padded(limit + 1));
    assert!(matches!(long, Err(Error::Unsupported)), "{long:?}");
}

/// Arguments at the ends of the number ranges, for every function that takes one.
#[test]
fn extreme_arguments_never_panic() {
    let numbers = [
        "0",
        "-1",
        "9223372036854775807",
        "-9223372036854775808",
        "9223372036854775808",
        "67108864",
        "67108865",
        "1e308",
        "-1e999",
        "5e-324",
        "-0.0",
        "NULL",
        "''",
        "x'f0ff00'",
        "'-9223372036854775809'",
        "'nan'",
        "'5373484.5'",
    ];
    let calls = [
        "abs(%)",
        "round(%,%)",
        "substr('aéz',%,%)",
        "substr(x'0102',%,%)",
        "char(%,%)",
        "zeroblob(%)",
        "length(zeroblob(%))",
        "instr(%,%)",
        "printf('%*d',%,%)",
        "printf('%.*f',%,%)",
        "printf('%.*g',%,%)",
        "printf('%!.*e',%,%)",
        "printf('%,d',%)",
        "printf('%.*c',%,'é')",
        "date(%)",
        "date('now',%||' days')",
        "datetime('2000-01-31',%||' months',%||' years')",
        "time(%,'unixepoch')",
        "datetime(%,'auto',%||' seconds')",
        "strftime('%J%s%G%V%f',%)",
        "timediff(%,%)",
        "julianday(%,'weekday 6')",
        "json_extract('[1,2]','$['||%||']')",
        "json_extract('[1,2]','$[#-'||%||']')",
        "json_array_length('[1]',%)",
        "'[1,2]'->%",
        "json_set('[1]','$['||%||']',%)",
        "json_valid('1',%)",
        "%<<%",
        "%>>%",
        "%/%",
        "%%%",
        "%*%",
        "%-%",
        "-%",
        "mod(%,%)",
        "pow(%,%)",
        "log(%,%)",
        "unhex(%,%)",
        "quote(%)",
        "soundex(%)",
        "sign(%)",
        "ceil(%)",
        "CAST(% AS INTEGER)",
        "CAST(% AS NUMERIC)",
        "(SELECT sum(a) FROM (SELECT % a UNION ALL SELECT %))",
        "(SELECT group_concat(a,%) FROM (SELECT % a))",
    ];
    let image = database(&[line("table", "t", 2, "CREATE TABLE t(a)")]);
    let mut db = Database::open_memory(&image, Access::Reader).unwrap();
    for call in calls {
        for a in numbers {
            for b in numbers {
                // A place for an argument is a `%` that starts no conversion.
                let mut sql = "SELECT ".to_string();
                let mut args = [a, b].into_iter().cycle();
                let mut quoted = false;
                for c in call.chars() {
                    quoted ^= c == '\'';
                    match c {
                        '%' if !quoted && call != "%%%" => sql.push_str(args.next().unwrap()),
                        _ => sql.push(c),
                    }
                }
                if call == "%%%" {
                    sql = format!("SELECT {a}%{b}");
                }
                let _ = query_in(&mut db, &format!("SELECT length(({}))", &sql[7..]));
            }
        }
    }
    db.close();
}

/// Repeated bytes must not take the product of both lengths.
#[test]
fn searches_in_repeated_bytes_end_soon() {
    let start = std::time::Instant::now();
    let sql = "SELECT instr(zeroblob(4000000), CAST(zeroblob(1000000)||x'01' AS BLOB)), \
               instr(CAST(zeroblob(3000000)||x'0102' AS BLOB), CAST(zeroblob(1000000)||x'01' AS BLOB)), \
               length(replace(hex(zeroblob(1000000)), hex(zeroblob(400000))||'1', 'x'))";
    assert_eq!(answer(sql), ok("0|2000001|2000000\n"));
    assert!(start.elapsed().as_secs() < 30);
}

/// All text that a statement computes counts towards one limit of 64 MiB. Here that is `n` bytes
/// for the blob, `2n` in hexadecimal, `2n + 2` for the format, and `2n + 11` for the result, in
/// which `%F` became `-4713-11-24`. So these are the largest format that fits and the smallest that does
/// not, and only the result of `strftime` is too much.
#[test]
fn a_format_that_grows_past_the_limit_is_refused() {
    let fits = 9_586_978;
    let format = |n: u64| format!("hex(zeroblob({n}))||'%F'");
    let result = answer(&format!("SELECT length(strftime({},0))", format(fits)));
    assert_eq!(result, ok("19173967\n"));
    let result = answer(&format!("SELECT length(strftime({},0))", format(fits + 1)));
    assert!(matches!(result, Err(Error::ResourceLimit)), "{result:?}");
    // The rest of the format still decides whether it is one.
    let sql = format!("SELECT strftime({}||'%q',0) IS NULL", format(fits + 1));
    assert_eq!(answer(&sql), ok("1\n"));
}
