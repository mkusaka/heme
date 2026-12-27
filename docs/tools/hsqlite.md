# hsqlite

Port of Blood's `bsqlite`: runs a SQL script on a SQLite 3 database file or in memory.

- Command line: `crates/heme-sqlite`, from `apps/bsqlite`.
- Engine: `crates/heme-sqlite-engine`, a port of `pkg/bsqlite`. See [the engine](hsqlite-engine.md) for its layers, port map and tests.

There is no C code in the program, and building it needs no C compiler. Only the tests build C SQLite, to act as another process.

Memory comes from [`heme-alloc`](heme-alloc.md), which has the rules of Blood's runtime for large blocks.

## What it does

- `hsqlite [--header] [--plan] DB [SQL]`; the script comes from standard input when `SQL` is missing. `DB` can be `:memory:`.
- Rows are tab separated, `NULL` is empty, text ends at its first NUL byte, and blobs are written raw.
- Nothing is printed until the whole script succeeds. Answers over 64 KiB wait in a file in `TMPDIR`.
- Each statement outside a transaction is committed by itself. A transaction still open at the end of the script, or when a statement fails, is rolled back.
- A script that only reads never creates or changes the database. An empty script does not open it.
- The time (`'now'`, `CURRENT_TIMESTAMP`) is read once per script. `'localtime'` is UTC.
- Exit code 1 is a failure, 2 is a usage error.

## Limits

`hsqlite` supports what Blood's engine supports, which is less than SQLite. When it refuses something it changes nothing, and says one of these:

| Message | Meaning |
|---|---|
| `hsqlite: unsupported SQLite feature` | The SQL, or an object in the database, is outside the supported set. It does not say which |
| `hsqlite: not a SQLite 3 database` | Another file format, or text stored as UTF-16 |
| `hsqlite: database is locked` | Another process holds the database. It fails at once; run the command again, or see Locks |
| `hsqlite: not found` | No such table or column. Also the contents of a virtual table that is not supported |
| `hsqlite: SQL syntax error at byte N` | A syntax error, or syntax that the parser does not know |

A few statements work but answer differently from SQLite, such as `log` with a base below 1. See [Differences from SQLite](#differences-from-sqlite-inherited-from-blood).

### Databases that can be read but not written

Every statement that writes fails with `unsupported SQLite feature` if the database has one of these. The other tables can be read.

| In the database | How to make it writable, with `sqlite3` |
|---|---|
| Statistics from `ANALYZE` or `PRAGMA optimize` | `DROP TABLE sqlite_stat1;` and the same for `sqlite_stat4` if it exists |
| An index on an expression | Drop the index |
| `auto_vacuum`, full or incremental | `PRAGMA auto_vacuum=0; VACUUM;` |
| Schema format 1, 2 or 3, from very old versions | `VACUUM;` |
| An `rtree`, `fts3` or `fts4` table, or an `fts5` table with options such as `prefix=` or `tokenize='trigram'` | Drop the table |

Some vendors build `sqlite3` so that every new database has `auto_vacuum` or an old schema format. Seen in the `sqlite3` of the Android SDK (3.50.4) and of the macOS 26 images of GitHub Actions, not in that of macOS 27. Databases made by `hsqlite` itself, or by a standard SQLite, are writable.

### Databases that cannot be opened

A database with UTF-16 text is refused even for reading, as `not a SQLite 3 database`. Convert it with `sqlite3 old.db .dump | sqlite3 new.db`.

### Locks

- Without a write-ahead log (`journal_mode=DELETE`), reading is refused as soon as another process has started to write, even before it commits. SQLite would still read the old contents.
- In WAL mode reading works while another process writes. `PRAGMA busy_timeout=MS` at the start of the script makes a write statement wait for the other writer, but not a transaction that has already read.
- Without a log, `busy_timeout` does not help: the database is refused when it is opened.

### SQL that is not supported

These fail with `unsupported SQLite feature`:

- Queries: `WITH RECURSIVE`, `RIGHT`, `FULL` and `NATURAL` joins, `REGEXP`, `MATCH` outside FTS5, most correlated subqueries outside the result columns, `ORDER BY` inside an aggregate, custom collations.
- Functions: `json_group_array`, `json_group_object`, `json_pretty`, all `jsonb` functions, `median`, `load_extension`; table functions other than `json_each` and `json_tree`, such as `generate_series` and `pragma_table_info`.
- FTS5: in a search, everything except words, prefixes (`word*`), phrases (`"two words"`) and `AND`. So no `OR`, `NOT`, `NEAR`, column filters or parentheses. `bm25`, and searching with `table('word')`. `ORDER BY rank` fails with `not found`, `highlight` and `snippet` with a syntax error.
- Statements: `ATTACH`, `DETACH`, `ANALYZE`, `EXPLAIN` (use `--plan`), `VACUUM INTO`, `TEMP` tables, indexes on expressions, virtual tables other than `fts5`, some trigger bodies.
- PRAGMAs: `quick_check` (use `integrity_check`), `max_page_count`, `compile_options`, setting `temp_store`; changing `encoding`, `auto_vacuum`, or `page_size` after the file has content.

These fail with a syntax error: `UPDATE ... FROM`, `DELETE ... ORDER BY ... LIMIT`, `WITH ... INSERT`, and the dot commands of the `sqlite3` shell.

A transaction in WAL mode is refused when the log would exceed 262,144 pages (1 GiB with 4 KiB pages).

## Differences from Blood

- When standard output is closed at startup and standard input is not (`bsqlite DB 'SELECT ...' >&-`), Blood writes its answer over the start of the database file and reports success. `hsqlite` leaves the database intact and reports `i/o error`. In 70 runs with every combination of closed streams, Blood damaged 16 throwaway databases and `hsqlite` none. A closed standard error alone does no harm in either.
- Messages and `--version` name `hsqlite`.

## Differences from SQLite inherited from Blood

Both engines give the first answer, `sqlite3` the second:

| SQL | Blood and Heme | SQLite |
|---|---|---|
| `SELECT log(0.5, 8)`, a base between 0 and 1 | `-3.0` | `NULL` |
| `CREATE TABLE t(a INT); INSERT INTO t VALUES(-0.0); SELECT typeof(a) FROM t` | `real` | `integer` |
| `CREATE TABLE t(a DOUBLE, b INT AS (a+1) VIRTUAL); INSERT INTO t VALUES(-9.2233720368547758e+18); SELECT typeof(b) FROM t` | `integer` | `real` |
| `CREATE TABLE t(id INTEGER PRIMARY KEY DESC); INSERT INTO t VALUES(NULL),(1); SELECT 5 IN (SELECT id FROM t)` | `NULL` | `0` |
| `CREATE TABLE t(a, b DOUBLE AS (length(a)) VIRTUAL); INSERT INTO t(a) VALUES('xx'); SELECT b FROM t ORDER BY b` | `2.0` | `2` |

Storing `-0.0` is a defect in Blood with a consequence. SQLite stores `-0.0` in an integer column as the integer 0, Blood as a real. In a `REAL` column both read back as `0.0`, but the stored bytes differ in the same way. When SQLite later updates another column of that row, it rewrites the row but not the index entry, and `integrity_check` then reports an index that is in order:

```sh
bsqlite n.db "CREATE TABLE t(a INT, b); CREATE INDEX i ON t(a); INSERT INTO t VALUES(-0.0, 1)"
sqlite3 n.db "UPDATE t SET b = 2"
bsqlite n.db "PRAGMA integrity_check"   # wrong # of entries in index i
hsqlite n.db "PRAGMA integrity_check"   # wrong # of entries in index i
sqlite3 n.db "PRAGMA integrity_check"   # ok
```

`REINDEX` clears it. No value is lost.

## Port map

| Blood | Heme | State | Notes |
|---|---|---|---|
| `apps/bsqlite/main.blood` | `main.rs`, `startup.rs`, `completions/` | same | `startup.rs` records descriptors that were closed at startup, because the Rust runtime reopens them |
| `pkg/bsqlite` | `crates/heme-sqlite-engine` | same | See its own port map |

## Test map

| Blood | Tests | Heme | Ported | Not ported |
|---|---:|---|---:|---|
| `apps/bsqlite/main_tests.blood` | 28 | `tests/main_tests.rs` | 25 | 3, see below |

The tests run the binary on real files instead of Blood's in-memory services. They use the same database image, `tests/fixtures/basic.db`. Where there is no `/dev/full`, a descriptor that is not open for writing stands for a full standard output.

Not ported, because the test needs a service of Blood's that a separate process cannot be given:

- "SQL dates use the time each run starts" sets the clock and counts how often it is read.
- "the public typed and descriptor APIs agree on binary binds and descriptor ownership" tests the library interface of `pkg/bsqlite`.
- "a full disk prints database or disk is full" needs a simulated disk.

## Verification

Compared with the Blood binary and with `sqlite3` 3.54, on macOS ARM64. Output, errors, exit codes and plans are compared, and after every step the bytes of the database, log and journal. Only the random salts of a log, and the checksums that depend on them, are left out.

| Compared | Amount | Differences from Blood |
|---|---:|---|
| Conformance cases, live and against the recorded answers | 471 | none |
| Statements from the engine's own tests in Blood | 17,977 | none |
| Queries of Blood's own oracle | 66 | none |
| Random scripts on a file | 18,411 steps | none |
| Random scripts where Blood, Heme and `sqlite3` take turns writing one file | 7,753 steps | none |
| Random scripts in memory | 5,000 | none |
| Files left behind by a killed process | 800 | none |
| Locks held by other processes, and damaged or unusual files | 296 | none |
| Statements on a table with a million rows | 20 | none |

Six mixes of concurrent writers (Blood, Heme, `sqlite3`) lost no change. With an earlier build, of 1,320 random queries, two gave another answer than `sqlite3`; Blood gives the same as Heme for both.

## Benchmark

CPU time, peak RSS and instructions; the shell is the system's `sqlite3` 3.54. macOS ARM64, on a machine with other work. Provisional: do not publish these.

| Workload | sqlite3 | Blood | Heme |
|---|---|---|---|
| group-by-scan | 286 ms / 12 MiB / 1,327 M | 32 ms / 17 MiB / 412 M | 29 ms / 13 MiB / 378 M |
| dump-300000-rows | 177 ms / 12 MiB / 2,423 M | 65 ms / 17 MiB / 885 M | 58 ms / 13 MiB / 805 M |
| indexed-lookups | 58 ms / 11 MiB / 271 M | 42 ms / 16 MiB / 353 M | 40 ms / 12 MiB / 309 M |
| insert-select-memory | 45 ms / 5 MiB / 482 M | 89 ms / 36 MiB / 1,342 M | 77 ms / 38 MiB / 1,180 M |
| join-rowid | 101 ms / 11 MiB / 453 M | 73 ms / 16 MiB / 470 M | 65 ms / 12 MiB / 407 M |
| window-row-number | 437 ms / 11 MiB / 2,929 M | 305 ms / 202 MiB / 2,434 M | 227 ms / 195 MiB / 1,944 M |
| union-except | 38 ms / 12 MiB / 395 M | 421 ms / 107 MiB / 2,736 M | 244 ms / 120 MiB / 1,736 M |
| long-text-functions | 160 ms / 12 MiB / 1,972 M | 600 ms / 16 MiB / 6,571 M | 220 ms / 12 MiB / 2,810 M |
| fts5-build-and-match | 23 ms / 5 MiB / 240 M | 269 ms / 15 MiB / 3,957 M | 215 ms / 12 MiB / 3,201 M |
| wal-update-all | 92 ms / 21 MiB / 842 M | 705 ms / 30 MiB / 9,150 M | 533 ms / 23 MiB / 6,982 M |
| repeated-join | 881 ms / 8 MiB / 7,004 M | 1,603 ms / 38 MiB / 7,048 M | 1,409 ms / 29 MiB / 5,622 M |

C SQLite is still much faster at some work, for Blood and Heme alike: 6 times at updating all rows in WAL mode, 6 times at `UNION`, 9 times at building an FTS5 index. It also needs less memory for sorting and windows. Blood and Heme are faster at grouping and at printing many rows.

Later builds search and compare text as Blood does. The row for long text and the instructions for `UNION` and FTS5 are from them; the instructions of the other rows changed by less than 1%.

Before that change, over 75 workloads (reads, writes, WAL, FTS5, window functions, JSON, long text; median of 3 runs), the geometric mean relative to Blood was 0.84 for CPU time, 0.85 for instructions and 0.78 for peak RSS. The answers are the same. Heme is not better everywhere:

- Up to 6% more instructions: `printf`, `group_concat`, `GLOB` and sorting of long text.
- Up to 13% more memory: `UNION` and `EXCEPT` of large tables, `INSERT ... SELECT`, and subqueries that look up many rows.

A later comparison on macOS has 127 cases. The geometric mean relative to Blood is 0.86 for instructions and 0.77 for peak RSS, and the answers are the same. Three cases need over 10% more instructions: `json_object` with `json_extract` (1.13) and `printf` (1.12), which make many small allocations, and a 4 MB script that holds only comments (1.24).

A script that repeats a statement does not grow. Peak memory footprint in MB, for one statement and for 64:

| Statement | Blood | Heme | Heme without `heme-alloc` |
|---|---|---|---|
| `IN (SELECT ...)` | 34, 38 | 39, 52 | 31, 477 |
| Join | 28, 32 | 23, 28 | 17, 456 |
| `UNION` | 45, 46 | 49, 51 | 39, 511 |
| `ORDER BY` | 24, 28 | 17, 22 | 15, 280 |
| Window function | 36, 44 | 33, 52 | 32, 301 |
