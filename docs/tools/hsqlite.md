# hsqlite

Port of Blood's `bsqlite` command line (`apps/bsqlite`). Crate: `crates/heme-sqlite`.

## The engine is not ported

Blood's `bsqlite` is a thin CLI over `pkg/bsqlite`, a SQLite reader and writer of about 110,000 lines written in Blood. `hsqlite` ports only the CLI. It runs statements on **the C SQLite library** bundled by `rusqlite` (`libsqlite3-sys`), version 3.55.0, the version Blood reports as well.

Consequences:

- Building needs a C compiler for the target. Cross-compiling needs a cross C toolchain.
- Performance and memory results say how C SQLite compares with Blood's engine. They say nothing about a Rust rewrite.
- Query planning, locking, durability and recovery are SQLite's, not Blood's.
- SQL that Blood rejects for reasons this port does not check for is executed. See below.

## What the CLI does

- `hsqlite [--header] [--plan] DB [SQL]`; the script comes from standard input when `SQL` is missing.
- Rows are tab separated, `NULL` is empty, text ends at its first NUL byte, and blobs are written raw.
- Nothing is printed until the whole script succeeds. Answers over 64 KiB wait in an unlinked temporary file, not in memory.
- Each autocommit statement is durable by itself. A transaction still open at the end of the script, or when a statement fails, is rolled back.
- A script that only reads opens the database read-only and never creates it. An empty script does not open it at all.
- Errors come from a closed set of 16 messages. Exit code 1 is a failure, 2 is a usage error.

## How Blood's behavior is matched

| Behavior | Mechanism | Module |
|---|---|---|
| Statement boundaries and lexical errors | port of Blood's lexer | `lex.rs` |
| Unsupported syntax | token checks before SQLite sees the statement | `admit.rs` |
| Unsupported functions | SQLite authorizer with Blood's function list | `admit.rs`, `engine.rs` |
| PRAGMA set and engine settings | port of Blood's PRAGMA grammar; settings are answered with Blood's values | `pragma.rs` |
| Error messages | SQLite result code, message and offset mapped to Blood's set | `error.rs` |
| `--plan` | statement shape plus `EXPLAIN QUERY PLAN` | `plan.rs` |

Also set to match: double-quoted text is always a name, foreign keys start off, `'localtime'` is UTC, there is no busy timeout, and names starting with `file:` are ordinary files.

## Port map

| Blood | Heme | State | Notes |
|---|---|---|---|
| `apps/bsqlite/main.blood` | `main.rs`, `output.rs`, `startup.rs`, `completions/` | same | The 64 KiB answer buffer and the spill file, which Blood keeps in the engine, are in `output.rs` |
| `pkg/bsqlite` | `rusqlite` (C SQLite), `engine.rs`, `lex.rs`, `admit.rs`, `pragma.rs`, `plan.rs`, `error.rs`, `math.rs` | replaced | Not a port, see above. `crates/heme-sqlite-engine` is to take its place |

## Test map

| Blood | Tests | Heme | Ported | Not ported |
|---|---:|---|---:|---|
| `apps/bsqlite/main_tests.blood` | 28 | `tests/main_tests.rs` | 25 | 3, see below |

The tests run the binary on real files instead of Blood's in-memory services. They use the same database image, `tests/fixtures/basic.db`. Where there is no `/dev/full`, a descriptor that is not open for writing stands for a full standard output.

Not ported:

- "SQL dates use the time each run starts" sets the clock and counts how often it is read. C SQLite reads the time itself, once per statement.
- "the public typed and descriptor APIs agree on binary binds and descriptor ownership" tests the library interface of `pkg/bsqlite`, not the command line.
- "a full disk prints database or disk is full" needs Blood's simulated disk. The mapping of SQLite's error to that message is part of `error.rs`.

## Differences from Blood

Dialect:

- `hsqlite` accepts some SQL that Blood rejects as unsupported, such as general correlated subqueries, some trigger bodies and some `ALTER TABLE` forms. The checks cover the exclusions listed in Blood's README, not every internal limit.
- Blood reads a script's time once. SQLite reads it once per statement.
- `json_each` and `json_tree` number their `id` and `parent` columns differently.
- Math functions can differ in the last digit. The bundled SQLite is built without them, so `math.rs` registers them.
- `printf('%.3f', x)` prints zeros after 17 significant digits. Blood prints the exact decimal value.
- The text `'Inf'` is true as a condition. Blood treats it as false.
- `group_concat` without an order can list its values in another order when an index is used.
- FTS5 accepts `OR` and `NOT` queries and auxiliary columns such as `rank`, which Blood refuses.

Errors:

- The category matches in the tested cases, but the byte offset of a syntax error can differ. SQLite reports no position for semantic errors, and these are derived or fall back to 0.
- Malformed JSON and JSON paths always report offset 0.
- When a statement has more than one problem, the two engines can report different ones.

`--plan`:

- Blood names the path its executor took, which depends on table contents. `hsqlite` derives the name from SQLite's plan, so it can say `secondary index range` or `hash join` where Blood scans because a table is small or empty.

Files:

- `PRAGMA mmap_size`, `threads` and `bsqlite_fast_paths` only report Blood's values. `cache_size` starts at Blood's 8 MiB for reading and 16 MiB for writing, and takes effect.
- A read-only script on a WAL database whose `-wal` file is absent or empty opens it as immutable, so that no `-wal` or `-shm` is left behind. Another process that starts writing during such a read is not detected.
- When a crash left a rollback journal, reading rolls the database back on disk. Blood applies the journal in memory and leaves the files alone.
- When a crash left a `-wal` without `-shm`, reading creates the `-shm` file and leaves it. Blood reads the log without it.
- When standard output or standard error is closed at startup, Blood can write its output into the database file and corrupt it. `hsqlite` leaves the database intact and reports `i/o error` if it has output to print.
- Blood fully checks an existing database before writing. SQLite does not.

## Verification

- Conformance: 471 cases, 447 pass, 24 known divergences, each with its reason in `conformance/cases/hsqlite.toml`. They are error offsets and precedence, plan names, `json_each` ids and FTS5 `NOT`.
- Random comparison with Blood: 33 of 1,400 generated scripts differed. The ones inspected were SQL that Blood does not support (most of them), last digits of math functions and `printf`, `group_concat` order, and the text `'Inf'` used as a condition.
- Integration tests cover file creation, atomic output, locks held by another connection, WAL and crash leftovers, spilling, closed pipes and invalid databases. An ignored test checks that each tool reads the other's files: `HEME_BLOOD_BIN=... cargo nextest run -p heme-sqlite --run-ignored only`.
- Not verified: Linux. The bundled SQLite needs a cross C compiler, which was not available.

## Benchmark

This compares C SQLite with Blood's engine. `sqlite3` is the system's build.

Provisional: median of 6 runs and peak RSS on macOS ARM64, with a 1-minute load average above 200 from other work. Do not publish these.

| Workload | sqlite3 | Blood | Heme |
|---|---|---|---|
| group-by-scan | 558 ms / 11 MiB | 38 ms / 17 MiB | 392 ms / 13 MiB |
| dump-300000-rows | 357 ms / 11 MiB | 94 ms / 17 MiB | 125 ms / 15 MiB |
| indexed-lookups | 88 ms / 11 MiB | 54 ms / 16 MiB | 62 ms / 13 MiB |
| insert-select-memory | 74 ms / 5 MiB | 106 ms / 36 MiB | 68 ms / 5 MiB |
