# hsqlite

Port of Blood's `bsqlite`: runs a SQL script on a SQLite 3 database file or in memory.

- Command line: `crates/heme-sqlite`, translated from `apps/bsqlite` by `blood2rs`.
- Engine: `crates/heme-sqlite-engine`, a port of `pkg/bsqlite`. See [the engine](hsqlite-engine.md) for its layers, port map and tests.

There is no C code in the program, and building it needs no C compiler. Only the tests build C SQLite, to act as another process.

Memory comes from `SmallHeap` of [`heme-alloc`](heme-alloc.md): Blood's allocator for small blocks, and the rules of its runtime for large ones.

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

## Functions of Blood's std and what stands for them

Every function of the engine that has a fast path, vectors, or a capacity was compared with its source, 580 in all, and so was each function of Blood's std that the engine calls. One difference in speed is left: when `SecureMap` grows, Blood reserves room for its keys, values and hashes at once, and the engine lets the three vectors grow by themselves. What is not translated from Blood is listed here, with the instructions of the function by itself relative to Blood's (macOS ARM64, `SmallHeap`, the same calls on the same inputs, least of 5 runs).

| Blood | Rust | Instructions | Same behavior |
|---|---|---:|---|
| `Vec.sort_by`, `slice.sort_by` | `slice::sort_by` | 0.08 to 0.21 | Both are stable. See below for the comparisons |
| `slice.sort_unstable_by`, `sort_unstable` of a struct | the same names | 0.23 to 0.40 | See below |
| `slice.copy_within` | the same name | 0.06 to 0.59 | yes |
| `slice.to_vec`, `Vec.filled` | `to_vec`, `vec![x; n]` | 0.60 to 0.81, 0.45 to 0.58 | yes |
| `Vec.push` | the same name | 0.73 to 0.92 | The capacity differs: Rust doubles, Blood fills the size class of the block |
| `Vec.push_bytes` | `extend_from_slice` | 0.72 to 1.13 | as above |
| `text.ascii_lower_str` | `str::to_ascii_lowercase` | 0.61 | yes: ASCII only |
| `text.trim` | `trim_ascii` | not measured | Both remove space, tab, line feed, form feed and carriage return. `str::trim` also removes U+000B, U+0085, U+00A0, U+3000 and others |
| `f64.round`, `trunc`, `floor`, `ceil`, `abs`, `copysign`, `sqrt` | the same names | not measured | yes, also for halves and for zeros with a sign |
| Integer to `f64` and back | `as` | not measured | The engine checks the range before each conversion, as Blood does |

Translated from Blood, by itself: reading integers 0.94 (`i64`), 0.90 (`u64`), 0.98 (hexadecimal), and decimals 0.91; checked text 0.76 (short) and 0.94 (500 bytes and more); sorting `u64` 0.81 to 0.99, and in place 0.73 to 1.23; copying 1 to 4,096 bytes 0.68 to 0.81; appending to a buffer 0.55 to 0.65. Doubling the quotes of a name needs 1.30; it happens once for a statement that changes the schema.

### The comparisons that are sorted with

Rust's sorts may stop the program if a comparison contradicts itself. Blood's do not. Every comparison that the engine passes to a sort is a total order:

| Sorted | Comparison | Why it is total |
|---|---|---|
| Integers, page numbers, tokens, row numbers, group keys | integers or bytes, field by field | |
| Rows for `ORDER BY` and windows | `compare_owned_term`, then the number of the row | NULL, numbers, text, blobs, in this order. NaN counts as NULL. An integer and a real are compared without rounding |
| Rows for `UNION`, `INTERSECT`, `EXCEPT` | `compare_owned` | As above without NaN: what reads or computes a real makes NaN NULL |
| Text with `NOCASE` or `RTRIM` | `compare_text` | Lexicographic after ASCII letters are folded, up to the first NUL and then by length; or after the spaces at the end are left out |
| Records of a new index | `compare_split`, then the number of the record | An error counts as equal, which would not be total. The records are made by the engine just before, so there is none |
| With a collation of the user | none | The statement is refused before anything is sorted |

Items that compare as equal cannot be told apart in a result where the sort is not stable: each such comparison ends with the number of the row, or the keys are distinct.

`every_comparison_of_values_that_a_sort_uses_is_a_total_order` checks the laws of an order on every three of over 100 values: limits of integers, integers that `f64` cannot hold, infinities, NaN, NUL bytes, and text that is equal only without case or trailing spaces. 340 comparisons with Blood sort 20 tables of such values, with NaN written into the file, and compare the indexes over them byte by byte.

## Differences from Blood

- When standard output is closed at startup and standard input is not (`bsqlite DB 'SELECT ...' >&-`), Blood writes its answer over the start of the database file and reports success. `hsqlite` leaves the database intact and reports `i/o error`. See "Closed standard streams" in [heme-rt](heme-rt.md). In 70 runs with every combination of closed streams, Blood damaged 16 throwaway databases and `hsqlite` none. A closed standard error alone does no harm in either.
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

## File map

| Blood | Heme |
|---|---|
| `apps/bsqlite/main.blood` | `src/main.rs` |
| what Blood's deriver writes for its command line | `src/expanded/main.rs` |
| `pkg/bsqlite` | `crates/heme-sqlite-engine`, see its own port map |

## Hand edits

- `src/engine.rs` passes the engine on, and turns the texts of its errors and plans into those of `heme-rt`.
- 21 translated tests have `#[ignore]`, see the test map.

## Test map

`apps/bsqlite/main_tests.blood` has 28 tests. The engine still has a runtime of its own, so it does not see the files, clock and streams that a translated test puts in place of the real ones. Until it shares `heme-rt`:

- "translated": the test runs as `blood2rs` writes it, in `src/tests/main.rs`. These tests end before the engine is reached.
- "binary": the same inputs and assertions in `tests/main_tests.rs`, run with the real program and real files. The translated form is there too, with `#[ignore]`.
- "not ported": needs a service that a separate process cannot be given. The translated form waits with `#[ignore]`.

| Test | State |
|---|---|
| help and version print and exit 0, and a broken stdout is a quiet success | translated |
| help prints the user-facing description without the internal switch comment | translated |
| a failed help or version write is an i/o failure | translated |
| duplicate, malformed and unknown flags and missing or extra operands are usage | translated |
| empty stdin and empty SQL are silent and do not create a database | binary |
| each :memory: script gets a fresh private database | binary |
| SQL dates use the time each run starts | not ported: needs a clock that the test sets |
| two positionals run one query, and -- keeps them positional | binary |
| a query error and an unreadable database exit 1 | binary |
| plan writes exactly one plan line to stderr and nothing to stdout | binary |
| plan stays silent on empty, comment-only and semicolon-only scripts without opening the database | binary |
| a multi-row answer reaches stdout through Stdio byte for byte, and its stage leaves nothing behind | binary |
| a normal answer goes from memory to stdout and never touches the temp directory | binary |
| an answer past 64 KiB spills under the temp directory and replays byte for byte | binary |
| --header puts the column names first | binary |
| with no SQL operand the script is read from stdin | binary |
| SQL that is not UTF-8 or carries a NUL is usage and exits 2 | translated |
| a SQL or runtime failure exits 1, says why on stderr, and prints no partial answer | binary |
| a broken stdout ends a query quietly, and a full one is an i/o failure | binary |
| an answer of up to 64 KiB ending in a number never needs the temp directory | binary |
| engine Usage from SQL semantics exits 1, not the CLI's usage 2 | binary |
| a spilled answer to a broken stdout is a quiet success that leaves nothing behind | binary |
| a repeated flag is refused once, with the standard duplicate block | translated |
| the public typed and descriptor APIs agree on binary binds and descriptor ownership | not ported: tests the library interface of `pkg/bsqlite` with the services of `std` |
| bsqlite entry fails closed on non-UTF-8 argv via Env.Test before creating or touching U+FFFD sibling DB | translated |
| an exact 65536-byte SELECT followed by a 0-byte DML statement needs no temp dir | binary |
| read-only CLI batches allow BEGIN and SAVEPOINT without taking a writer lease | binary |
| a full disk prints database or disk is full on stderr and exits 1 | not ported: needs a simulated disk |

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
| Statements with 18 characters that some programs take for white space, at every gap and around numbers and arguments | 7,290 | none |
| Sorts and indexes over values that are hard to compare | 340 | none |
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

A comparison on macOS has 261 cases: reads, writes, WAL, FTS5, window functions, JSON, long text, errors, and 134 of them with text that is not ASCII (median of 5 runs). The answers, the errors and the bytes of the files are the same. The geometric means relative to Blood are 0.82 for instructions, 0.83 for CPU time and 0.86 for peak RSS.

- **No case needs over 1.03 times the instructions.** The highest is `GLOB` on long text.
- **Two kinds of expressions** need up to 4% more instructions since the functions of `std` come from `heme-rt`. Their source did not change:
  - A sum of 59 columns needs about 12 instructions more for each operator. The compiler now calls a function that frees values, where it used to expand it in place. It still needs 0.79 times the instructions of Blood.
  - `a || b` needs about 3% more, and 0.75 to 0.84 times those of Blood. Appending to a new buffer takes 0.64 times the instructions of Blood by itself, before 0.57. That is *likely* the reason.
- **Memory:** up to 17% more than Blood for subqueries that look up many rows, `UNION` and `EXCEPT` of large tables, `INSERT ... SELECT`, and upserts.

A script that repeats a statement does not grow without end. Peak memory footprint in MB, for one statement and for 64, the lower of two runs. The last column is the engine with `heme_alloc::Heap`, which does not keep small blocks:

| Statement | Blood | Heme | Heme with `Heap` |
|---|---|---|---|
| `IN (SELECT ...)` | 35, 40 | 42, 54 | 40, 49 |
| Join | 29, 34 | 25, 30 | 24, 30 |
| `UNION` | 46, 49 | 53, 55 | 51, 54 |
| `ORDER BY` | 23, 30 | 19, 24 | 18, 23 |
| Window function | 33, 43 | 34, 53 | 34, 55 |
