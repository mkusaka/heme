# hsqlite engine

Port of Blood's `pkg/bsqlite` to Rust. `crates/heme-sqlite` uses `crates/heme-sqlite-engine` for execution.

## Blood v0.0.28 update (partial)

- [CLI and connection changes](hsqlite.md#engine-update-toward-blood-v0028-partial) include per-connection random state and ordinal handling.
- Row-value assignments flatten the targets and resolve subquery slots before mutation. `tests/write_subquery.rs` covers both new upstream tests, including swaps, subquery width, correlated reads, upserts and triggers.
- `MAX` can seek the end of a rowid or index tree. `tests/query_max_seek.rs` covers the three upstream cases, including page request bounds, collations and damaged entries. The test reads the closed database rather than calling `export_bytes`; the prepared statement representation has no `Bound`/`Dynamic` distinction to assert.
- `query/index/disjunctive.rs` plans bounded rowid and secondary probes for `IN` and `OR`. Six of the nine cases in `query/index/disjunctive_tests.blood` have counterparts in `tests/query_index_disjunctive.rs`. Internal `run_query` and forced-alias assertions are incomplete. The remaining cases are `BoundSelect restores folded negated operands and matches query_params and fast_paths = 0` (no `BoundSelect` representation here), `resolve_operands folds negated ints for prepared DML and skips annotated nodes` (prepared DML not yet updated), and `trigger INSERT SELECT rejects negated subquery window frame offsets alongside NEW` (trigger/window validation not yet updated).

- FTS5 batches direct `INSERT SELECT` and normal-content `DELETE` in addition to `INSERT VALUES`. `Off`, `Eligible` and `Active` distinguish an open statement from a batch with a rollback mark. Reads spill earlier writes before collecting targets. Switching from deletes to inserts also spills, even on the same table. Triggers, commands, updates, contentless-delete tables and writes with parked readers stay eager. The 1 MiB spill threshold is unchanged.
- All five additions to `pkg/bsqlite/fts5/batch_tests.blood` are in `src/tests/fts5_batch_dml.rs`, including spill rollback, self-reads, interleaved triggers, foreign-key cascades and integrity checks against stock SQLite. This covers batching, not all upstream changes to FTS5 query processing.

### Regeneration scope

`blood2rs/gen.py hsqlite` targets `apps/bsqlite` and maps the `bsqlite` import to `crate::engine`. `scripts/blood2rs/parseall.py` parses `pkg/bsqlite`, but the checked-in generator has no output target for `heme-sqlite-engine`. Regenerating the CLI does not update this engine. For the batching change, compare `pkg/bsqlite/fts5/{batch,dml_match}.blood`, `session/schema_exec.blood` and `write/trigger/events.blood` between pins, then run `cargo nextest run -p heme-sqlite-engine -E 'test(fts5_batch)'`.

Most file and test maps below predate this update. A successful CLI comparison does not establish parity for all engine entry points.

## Earlier status
- 1,624 of the 1,685 upstream tests in scope are ported and pass. The Test map lists the other 61 with the reason for each; 59 of them need the C interface.
- The ported tests include power loss, I/O errors, a full disk and lock races, on a simulated disk, and Blood's allocation budgets.
- See Limits for database features outside the scope of the engine.

## Scope

The CLI enters the engine at `execute_script_stdio` (plus `error_text` and `plan_text`). A name-based call graph from there marks the following as unreachable, and they are not ported:

| Part | Why |
|---|---|
| `ffi*`, `cabi/` | C interface. Only the constants, the statement gate and small helpers other files use are ported, in `src/session/gate.rs`. |
| `oracle/` | Programs that compare Blood with `sqlite3`. |
| `storage/trace.blood` | A simulated disk used only by tests. |

The call graph matches names, not types, so it can call an unreachable function reachable, but not the reverse. Some unreachable functions in ported files are kept because the upstream tests call them.

## Limits

SQLite accepts databases that this engine does not. Blood has the same limits, checked with one small database for each row. Switching `hsqlite` from SQLite to this engine would take these databases away from its users.

| Database | Read | Write |
|---|---|---|
| `auto_vacuum` full or incremental | yes | `unsupported SQLite feature` |
| Schema format 1, 2 or 3 (`legacy_file_format`) | yes | `unsupported SQLite feature` |
| An index on an expression | yes | `unsupported SQLite feature` |
| A virtual table other than FTS5 (tried `rtree`, `fts4`) | yes | `unsupported SQLite feature` |
| UTF-16 text | `not a SQLite 3 database` | `not a SQLite 3 database` |

The read test counted the rows of an ordinary table in the same file, and the write test inserted one row into it. The write fails even when the statement does not touch the unsupported part. The list is not complete.

These worked for both: reserved bytes of 12 (what macOS creates) and 32, 8192-byte pages, `AUTOINCREMENT`, `STRICT`, generated columns, `CHECK`, views and plain indexes.

### The same limit as Blood: chains of generated columns written backwards

Opening a database finds the order of the generated columns by repeated passes over the table. When each column reads the one written after it, the time grows with the cube of their number, before any row is read. User time of `SELECT a FROM t` with one row:

| Columns | Blood | This engine |
|---:|---:|---:|
| 500 | 0.22 s | 0.16 s |
| 1,000 | 1.79 s | 1.26 s |
| 1,900 | 12.40 s | 8.80 s |

Written forwards, 1,900 columns take 0.04 s and 0.04 s. A candidate for M2: a work list finds the same order in one pass.

### Where Blood crashes and this engine answers

- **Virtual columns that read other virtual columns** (`sql/nested.rs`, `read_generated` in `sql/eval.rs`). Blood evaluates them by recursion. This engine continues a deep chain on a second stack of 64 MiB, keeps values after 64 nested reads for one row, and answers `query exceeds resource limit` when the second stack is full. Whether this stays is not decided.

  | Input, one row | Blood | This engine |
  |---|---|---|
  | 1,600 columns, each reads the one before | the answer | the same answer |
  | 1,900 columns, each reads the one before | killed by a stack overflow | the answer |
  | 18, 20 and 22 columns, each reads the one before twice | 0.01 s, 0.07 s and 0.29 s; the time doubles with each column | under 0.01 s |

  The tests are `a_long_chain_of_virtual_columns_does_not_exhaust_the_stack`, `a_chain_of_deep_virtual_columns_is_refused` and `columns_that_read_the_one_before_twice_are_computed_once` in `tests/corrupt_schema.rs`. On ordinary tables the results are equal: 1,500 queries on random tables with 2 to 90 generated columns gave the same output.
- A table with 30,000 columns. No test in this crate covers it.
- Damaged databases that trap in Blood get an error here. Which error is not compared.

## Layers

Blood has one flat namespace, and the files refer to each other in cycles. In Rust every module imports the crate root, which re-exports all modules. The usual direction of use is:

1. `rt`: the parts of Blood's `std` the engine needs (files, locks, shared mappings, SIMD lanes, the keyed map, text).
2. `error`, `value`, `real`: errors, values, comparison, REAL formatting.
3. `storage`: file format, pager, page pool, versions, WAL, rollback journal, locks, admission.
4. `tree`: cells, seeks, edits, balancing, bulk build.
5. `sql`, `functions`: lexer, parser, binding, scalar, JSON and date functions.
6. `schema`: DDL, catalog, foreign keys, introspection.
7. `query`: planning, scans, joins, aggregates, windows, subqueries.
8. `write`: INSERT, UPDATE, DELETE, upsert, triggers. `fts5`: full-text index.
9. `session`, `database`, `output`: transactions, prepared statements, pragmas, scripts, result output.

`storage/admit` is the exception: it checks a database before writing and needs the schema and SQL parser.

## Method

The Rust source was produced by a translator that parses Blood, infers types, and emits Rust with the original comments, followed by hand edits for ownership. This keeps algorithms, data structures and fast paths as they are. `@overflow(wrap)` functions use wrapping operations.

Changes that ownership rules forced:

- `Session::catalog` is an `Arc<Catalog>`, because Blood lends the catalog while the session is edited. Where Blood changes a catalog that is shared, `catalog_to_append` copies it.
- `run_compound_arm` takes the outer scopes of the query instead of the query, whose arm is still borrowed.
- Connection tags come from a counter instead of a heap address.
- `defer` and `errdefer` became closures or guards.

Blood traps on integer overflow. Rust does so only with `overflow-checks`, so the release profile needs this in the root `Cargo.toml`:

```toml
[profile.release.package.heme-sqlite-engine]
overflow-checks = true
```

Blood passes a large structure by reference without saying so. In Rust, a `Copy` structure of that size is copied for each call. The tables of decoded fields, row views, index plans and scans (208 to 648 bytes) are therefore passed as `&`.

Replacements in `rt`:

| Blood `std` | Rust |
|---|---|
| `std.slice.copy_bytes` | translated from Blood, in `src/rt/copy.rs`. `heme-rt` copies with Rust's function, which needs 1.11 to 1.42 times the instructions for 7 to 31 bytes. The other tools gain nothing from the translation, so it stays here |
| `text.eq_ignore_ascii_case` | the function of Rust with this name. Reading a schema of 600 tables needs 3 to 5% fewer instructions with it than with the translation |
| Searches, comparison and equality of bytes, checks of UTF-8, integers and decimals from and to text, JSON strings, `sort_u64`, `sort_i64`, `sort_unstable` of `u64`, growth of `Bytes`, dates, paths, SplitMix64, `SecureMap`, `SipKey` | [`heme-rt`](heme-rt.md), translated from Blood |
| Mathematical functions | the shared crate `heme-math` |
| `str` | `Str` of `heme-rt`: up to 23 bytes in place, as in Blood |
| Sorts with a comparison, and the rest of what is not translated | functions of Rust's library, with measurements in [hsqlite](hsqlite.md#functions-of-bloods-std-and-what-stands-for-them) |
| The address of an allocated box, which tells connections apart | a counter |
| Files, standard output, clock, shared mappings (`std.sys`) | the services of [`heme-rt`](heme-rt.md). `src/rt/fs.rs` and `src/rt/shm.rs` only pass them on |

What is left in `src/rt`, and why it is not in `heme-rt`:

| File | Lines | What it is |
|---|---:|---|
| `mod.rs` | 129 | The names that the engine has for functions of `heme-rt`, and `to_text` as a method |
| `bytes.rs` | 65 | `push_byte`, `push_bytes` and `make_room` as methods. `push_counted`, whose growth the memory budget of a statement counts |
| `copy.rs` | 98 | `std.slice.copy_bytes`, see above |
| `simd.rs` | 213 | The vectors of `heme-simd` with offsets of `u64`, as the engine has them |
| `fs.rs` | 83 | Calls of the file service with a path as text. A third is for tests |
| `shm.rs` | 16 | Refuses to map a file that is not one of the system |
| `layers.rs` | 273 | Tests only: a layer that defines some calls hands on the others |
| `sim.rs` | 82 | Tests only: the same for the simulated disk |
| `testing.rs` | 232 | Tests only: temporary directories, and starting `sqlite3` |

## Checks that must stay

Each of these was switched off once, on damaged databases. The engine then panicked or never returned. Do not remove or weaken them for speed.

| Check | Without it |
|---|---|
| `storage/admit/catalog.rs` `prove_free` | panic |
| `storage/format.rs` `SerialCursor::field` | panic |
| `storage/pager.rs` `read_exact` | endless loop |
| `storage/pager.rs` `install_log` | panic |
| `storage/undo_journal.rs` `journal_header` | panic |
| `storage/undo_journal.rs` `uj_segment_count` | panic |
| `tree/btree.rs` `check_freeblocks` | endless loop |
| `tree/btree.rs` `local_extent` | panic |
| `tree/node.rs` `layout_next` | panic |

## Lints

The crate allows the style lints that ask for a different arithmetic or control flow than Blood's (see `src/lib.rs`). Some of them would change results: `manual_is_multiple_of` answers instead of trapping on a zero divisor, and `manual_div_ceil` cannot overflow. Only rewrites that keep the meaning were applied: parentheses, `matches!` to `is_some` and its relatives, nested `if`, `mem::take`, redundant borrows and returns. By hand:

- An initial value the compiler proved unread became a late initialization.
- `n >= 0` on an unsigned `n` became `true`, and `x != x` became `is_nan()`.
- A `while` that always returned became an `if`.

## Remaining work

1. Decide what `hsqlite` does with the databases listed under Limits.
2. Use inline strings in more places if a measurement shows a gain.

## Port map

<!-- port:begin -->
| Blood file | Lines | Rust file | Lines | State |
|---|---:|---|---:|---|
| `cabi/abi.blood` | 263 | - | | out of scope |
| `database.blood` | 797 | `src/database.rs` | 1433 | translated |
| `error.blood` | 102 | `src/error.rs` | 124 | translated |
| `ffi.blood` | 954 | - | | out of scope |
| `ffi/bind.blood` | 864 | - | | out of scope |
| `ffi/calls.blood` | 1097 | - | | out of scope |
| `ffi/ext.blood` | 651 | - | | out of scope |
| `ffi/getters.blood` | 153 | - | | out of scope |
| `ffi/registry.blood` | 322 | - | | out of scope |
| `ffi/volume.blood` | 42 | - | | out of scope |
| `fts5/batch.blood` | 174 | `src/fts5/batch.rs` | 287 | translated |
| `fts5/bm25.blood` | 343 | `src/fts5/bm25.rs` | 490 | translated |
| `fts5/dml_match.blood` | 1486 | `src/fts5/dml_match.rs` | 2364 | translated |
| `fts5/fts5.blood` | 1110 | `src/fts5/fts5.rs` | 1853 | translated |
| `fts5/porter.blood` | 405 | `src/fts5/porter.rs` | 954 | translated |
| `fts5/query.blood` | 1027 | `src/fts5/query.rs` | 1653 | translated |
| `fts5/segment.blood` | 1122 | `src/fts5/segment.rs` | 1766 | translated |
| `fts5/tombstone.blood` | 243 | `src/fts5/tombstone.rs` | 361 | translated |
| `functions/datetime.blood` | 1114 | `src/functions/datetime.rs` | 1571 | translated |
| `functions/json1.blood` | 908 | `src/functions/json1.rs` | 1332 | translated |
| `functions/json1/eval.blood` | 817 | `src/functions/json1/eval.rs` | 1200 | translated |
| `functions/json1/path_ops.blood` | 765 | `src/functions/json1/path_ops.rs` | 1402 | translated |
| `functions/json1/tvf.blood` | 460 | `src/functions/json1/tvf.rs` | 720 | translated |
| `functions/scalar.blood` | 1041 | `src/functions/scalar.rs` | 1612 | translated |
| `functions/scalar/format.blood` | 956 | `src/functions/scalar/format.rs` | 1511 | translated |
| `memory.blood` | 183 | `src/memory.rs` | 298 | translated |
| `oracle/acid/edges.blood` | 932 | - | | out of scope |
| `oracle/acid/kill_matrix.blood` | 1066 | - | | out of scope |
| `oracle/acid/main.blood` | 1033 | - | | out of scope |
| `output.blood` | 405 | `src/output.rs` | 605 | translated |
| `query.blood` | 761 | `src/query.rs` | 1488 | translated |
| `query/aggregate.blood` | 781 | `src/query/aggregate.rs` | 1212 | translated |
| `query/aggregate/finish.blood` | 807 | `src/query/aggregate/finish.rs` | 1315 | translated |
| `query/compound.blood` | 539 | `src/query/compound.rs` | 957 | translated |
| `query/ctes.blood` | 289 | `src/query/ctes.rs` | 461 | translated |
| `query/exec.blood` | 1240 | `src/query/exec.rs` | 2085 | translated |
| `query/fast_scan.blood` | 1301 | `src/query/fast_scan.rs` | 2508 | translated |
| `query/fast_scan/agg.blood` | 1218 | `src/query/fast_scan/agg.rs` | 2313 | translated |
| `query/group_scan.blood` | 539 | `src/query/group_scan.rs` | 915 | translated |
| `query/index.blood` | 652 | `src/query/index.rs` | 1121 | translated |
| `query/index/access.blood` | 676 | `src/query/index/access.rs` | 1300 | translated |
| `query/index/plan.blood` | 1072 | `src/query/index/plan.rs` | 1807 | translated |
| `query/index/seek.blood` | 1354 | `src/query/index/seek.rs` | 2265 | translated |
| `query/join.blood` | 1669 | `src/query/join.rs` | 3039 | translated |
| `query/join/plan.blood` | 1108 | `src/query/join/plan.rs` | 2206 | translated |
| `query/join/probe.blood` | 1098 | `src/query/join/probe.rs` | 2085 | translated |
| `query/join/scan.blood` | 1282 | `src/query/join/scan.rs` | 2601 | translated |
| `query/local_scan.blood` | 940 | `src/query/local_scan.rs` | 1620 | translated |
| `query/pushdown.blood` | 1447 | `src/query/pushdown.rs` | 2350 | translated |
| `query/relation.blood` | 1305 | `src/query/relation.rs` | 2200 | translated |
| `query/results.blood` | 625 | `src/query/results.rs` | 1052 | translated |
| `query/results/project.blood` | 631 | `src/query/results/project.rs` | 1078 | translated |
| `query/subquery.blood` | 2806 | `src/query/subquery.rs` | 5227 | translated |
| `query/subquery/bind.blood` | 1339 | `src/query/subquery/bind.rs` | 2587 | translated |
| `query/subquery/row_set.blood` | 1137 | `src/query/subquery/row_set.rs` | 2394 | translated |
| `query/topk.blood` | 963 | `src/query/topk.rs` | 1772 | translated |
| `query/window/eval.blood` | 1349 | `src/query/window/eval.rs` | 2379 | translated |
| `query/window/frame.blood` | 387 | `src/query/window/frame.rs` | 695 | translated |
| `query/window/parse.blood` | 566 | `src/query/window/parse.rs` | 932 | translated |
| `real.blood` | 164 | `src/real.rs` | 282 | translated |
| `schema.blood` | 1112 | `src/schema.rs` | 1775 | translated |
| `schema/alter.blood` | 327 | `src/schema/alter.rs` | 556 | translated |
| `schema/alter_rows.blood` | 144 | `src/schema/alter_rows.rs` | 297 | translated |
| `schema/catalog.blood` | 196 | `src/schema/catalog.rs` | 416 | translated |
| `schema/ddl.blood` | 1136 | `src/schema/ddl.rs` | 1832 | translated |
| `schema/fk/actions.blood` | 530 | `src/schema/fk/actions.rs` | 953 | translated |
| `schema/fk/check.blood` | 266 | `src/schema/fk/check.rs` | 476 | translated |
| `schema/fk/ddl.blood` | 117 | `src/schema/fk/ddl.rs` | 232 | translated |
| `schema/fk/debt.blood` | 855 | `src/schema/fk/debt.rs` | 1424 | translated |
| `schema/fk/schema.blood` | 201 | `src/schema/fk/schema.rs` | 402 | translated |
| `schema/generated.blood` | 382 | `src/schema/generated.rs` | 619 | translated |
| `schema/introspect.blood` | 564 | `src/schema/introspect.rs` | 954 | translated |
| `schema/name_sites.blood` | 168 | `src/schema/name_sites.rs` | 378 | translated |
| `schema/rename.blood` | 243 | `src/schema/rename.rs` | 483 | translated |
| `schema/views.blood` | 100 | `src/schema/views.rs` | 192 | translated |
| `session.blood` | 869 | `src/session.rs` | 1584 | translated |
| `session/control.blood` | 933 | `src/session/control.rs` | 1465 | translated |
| `session/pragma.blood` | 398 | `src/session/pragma.rs` | 778 | translated |
| `session/pull.blood` | 881 | `src/session/pull.rs` | 1784 | translated |
| `session/pull/batch.blood` | 1034 | `src/session/pull/batch.rs` | 1898 | translated |
| `session/pull/cursor.blood` | 881 | `src/session/pull/cursor.rs` | 1702 | translated |
| `session/schema_exec.blood` | 1088 | `src/session/schema_exec.rs` | 1798 | translated |
| `session/statement.blood` | 893 | `src/session/statement.rs` | 1667 | translated |
| `session/statement/exec.blood` | 977 | `src/session/statement/exec.rs` | 1580 | translated |
| `session/writer.blood` | 1042 | `src/session/writer.rs` | 1715 | translated |
| `sql.blood` | 987 | `src/sql.rs` | 1665 | translated |
| `sql/bind.blood` | 1526 | `src/sql/bind.rs` | 2502 | translated |
| `sql/clauses.blood` | 864 | `src/sql/clauses.rs` | 1645 | translated |
| `sql/eval.blood` | 330 | `src/sql/eval.rs` | 571 | translated |
| `sql/expr.blood` | 901 | `src/sql/expr.rs` | 1563 | translated |
| `sql/lexer.blood` | 293 | `src/sql/lexer.rs` | 456 | translated |
| `sql/parameters.blood` | 193 | `src/sql/parameters.rs` | 397 | translated |
| `sql/slots.blood` | 519 | `src/sql/slots.rs` | 923 | translated |
| `storage/admit.blood` | 1768 | `src/storage/admit.rs` | 2878 | translated |
| `storage/admit/catalog.blood` | 1341 | `src/storage/admit/catalog.rs` | 2327 | translated |
| `storage/admit/index.blood` | 200 | `src/storage/admit/index.rs` | 305 | translated |
| `storage/format.blood` | 404 | `src/storage/format.rs` | 513 | translated |
| `storage/pager.blood` | 1163 | `src/storage/pager.rs` | 2043 | translated |
| `storage/pager/sidecars.blood` | 1019 | `src/storage/pager/sidecars.rs` | 1666 | translated |
| `storage/pool.blood` | 662 | `src/storage/pool.rs` | 1048 | translated |
| `storage/pool/pages.blood` | 671 | `src/storage/pool/pages.rs` | 1136 | translated |
| `storage/snapshot_guard.blood` | 891 | `src/storage/snapshot_guard.rs` | 1412 | translated |
| `storage/snapshot_guard/acquire.blood` | 844 | `src/storage/snapshot_guard/acquire.rs` | 1221 | translated |
| `storage/snapshot_guard/pin.blood` | 809 | `src/storage/snapshot_guard/pin.rs` | 1236 | translated |
| `storage/space.blood` | 329 | `src/storage/space.rs` | 525 | translated |
| `storage/trace.blood` | 157 | - | | test support, see Test map |
| `storage/undo_journal.blood` | 1117 | `src/storage/undo_journal.rs` | 1725 | translated |
| `storage/versions.blood` | 706 | `src/storage/versions.rs` | 1064 | translated |
| `storage/versions/seal.blood` | 868 | `src/storage/versions/seal.rs` | 1353 | translated |
| `storage/wal.blood` | 990 | `src/storage/wal.rs` | 1411 | translated |
| `storage/wal_write.blood` | 761 | `src/storage/wal_write.rs` | 1089 | translated |
| `storage/wal_write/checkpoint.blood` | 712 | `src/storage/wal_write/checkpoint.rs` | 1142 | translated |
| `storage/work.blood` | 1161 | `src/storage/work.rs` | 1793 | translated |
| `tree.blood` | 351 | `src/tree.rs` | 658 | translated |
| `tree/access.blood` | 531 | `src/tree/access.rs` | 988 | translated |
| `tree/balance.blood` | 621 | `src/tree/balance.rs` | 1059 | translated |
| `tree/btree.blood` | 922 | `src/tree/btree.rs` | 1361 | translated |
| `tree/btree/seek.blood` | 912 | `src/tree/btree/seek.rs` | 1835 | translated |
| `tree/bulk.blood` | 640 | `src/tree/bulk.rs` | 1140 | translated |
| `tree/bulk/build.blood` | 986 | `src/tree/bulk/build.rs` | 1497 | translated |
| `tree/bulk/compact.blood` | 716 | `src/tree/bulk/compact.rs` | 1114 | translated |
| `tree/cursor.blood` | 338 | `src/tree/cursor.rs` | 528 | translated |
| `tree/lists.blood` | 198 | `src/tree/lists.rs` | 375 | translated |
| `tree/lookup.blood` | 756 | `src/tree/lookup.rs` | 1271 | translated |
| `tree/mutate.blood` | 1095 | `src/tree/mutate.rs` | 2209 | translated |
| `tree/node.blood` | 1105 | `src/tree/node.rs` | 1752 | translated |
| `tree/node/edit.blood` | 1231 | `src/tree/node/edit.rs` | 2641 | translated |
| `value.blood` | 885 | `src/value.rs` | 1286 | translated |
| `write/autoinc.blood` | 418 | `src/write/autoinc.rs` | 587 | translated |
| `write/drain.blood` | 161 | `src/write/drain.rs` | 321 | translated |
| `write/fast_dml.blood` | 1322 | `src/write/fast_dml.rs` | 2404 | translated |
| `write/fast_dml/insert_emit.blood` | 960 | `src/write/fast_dml/insert_emit.rs` | 2141 | translated |
| `write/fast_dml/insert_stage.blood` | 1122 | `src/write/fast_dml/insert_stage.rs` | 2240 | translated |
| `write/fast_dml/update_checked.blood` | 1064 | `src/write/fast_dml/update_checked.rs` | 2178 | translated |
| `write/mutation.blood` | 1160 | `src/write/mutation.rs` | 2201 | translated |
| `write/mutation/apply.blood` | 1185 | `src/write/mutation/apply.rs` | 2368 | translated |
| `write/mutation/exec.blood` | 1183 | `src/write/mutation/exec.rs` | 2338 | translated |
| `write/subquery.blood` | 704 | `src/write/subquery.rs` | 1417 | translated |
| `write/trigger/bind.blood` | 827 | `src/write/trigger/bind.rs` | 1794 | translated |
| `write/trigger/events.blood` | 620 | `src/write/trigger/events.rs` | 1129 | translated |
| `write/trigger/parse.blood` | 317 | `src/write/trigger/parse.rs` | 602 | translated |
| `write/trigger/run.blood` | 631 | `src/write/trigger/run.rs` | 1231 | translated |
| `write/upsert.blood` | 677 | `src/write/upsert.rs` | 1149 | translated |
| `write/upsert/apply.blood` | 656 | `src/write/upsert/apply.rs` | 1358 | translated |
| `write/view.blood` | 393 | `src/write/view.rs` | 890 | translated |
| **ported files** | **105500** | | **184399** | |
<!-- port:end -->

## Test map

Each Blood `test` is one Rust test with the same inputs and assertions. Differences:

- Files in memory, the simulated disk, the captured output, the clock that stands still, and the recorded choices of property tests are those of [`heme-rt`](heme-rt.md), translated from Blood. A layer of a test that defines only some calls stands in front of them through `Front` in `src/rt/layers.rs`, which hands on the others.
- A failing property test prints its choices. Blood also shrinks them.
- A test that takes a seed runs with seeds 0 to 3.
- Rust does not count copies of buffers. The one test that also limits them, of the histograms of `storage/admit`, looks at the bytes that are allocated instead.
- The two `wal_concurrency` tests with a second task use a thread.
- `size_of::<ExprNode>()` may be at most 72. Blood asserts exactly 72, which is its own layout. The test guards against growth, and Rust packs the node into 56.
- Tests that call `sqlite3` first ask for stock defaults (`persist_wal` 0, `auto_vacuum` 0, schema format 4), because vendor builds change them.
- The tests of Blood's `std` are in `heme-rt`. Checks of its functions against those of Rust, which this port added, are in `crates/heme-rt/tests/against_rust.rs`.
- `own_checks.rs` holds tests of this port only: a query result allocates one vector per row, a script answer allocates nothing per row, more columns do not allocate more, names of 22 to 26 bytes behave alike, and every comparison that a sort uses is a total order. `stock_sqlite.rs` holds the `sqlite3` settings.

<!-- tests:begin -->
| Blood test file | Tests | Unit | Rust file | Ported | Not ported |
|---|---:|---|---|---:|---|
| `arena_tests.blood` | 4 | T1 | `src/tests/arena.rs` | 4 |  |
| `b10e_tests.blood` | 4 | T1 | `src/tests/b10e.rs` | 3 | 1: pending |
| `bulk_b8_tests.blood` | 17 | T2 | `src/tests/bulk_b8.rs` | 17 |  |
| `cabi/abi_tests.blood` | 1 | - | - | 0 | 1: exercises the C interface, which is out of scope |
| `cache_size_tests.blood` | 4 | T1 | `src/tests/cache_size.rs` | 4 |  |
| `concurrent_stmt_tests.blood` | 19 | T6 | `src/tests/concurrent_stmt.rs` | 16 | 3: pending |
| `conflict_tests.blood` | 13 | T6 | `src/tests/conflict.rs` | 13 |  |
| `connection_tests.blood` | 6 | T6 | `src/tests/connection.rs` | 6 |  |
| `disk_full_tests.blood` | 12 | T1 | `src/tests/disk_full.rs` | 12 |  |
| `dml_counters_tests.blood` | 10 | T6 | `src/tests/dml_counters.rs` | 10 |  |
| `drain_batch_tests.blood` | 12 | T6 | `src/tests/drain_batch.rs` | 0 | 12: pending |
| `dst_cut_tests.blood` | 3 | T1 | `src/tests/dst_cut.rs` | 3 |  |
| `dst_regress_tests.blood` | 15 | T1 | `src/tests/dst_regress.rs` | 15 |  |
| `durability_audit_tests.blood` | 13 | T1 | `src/tests/durability_audit.rs` | 13 |  |
| `ergonomics_tests.blood` | 16 | T6 | `src/tests/ergonomics.rs` | 15 | 1: pending |
| `exclusive_wal_tests.blood` | 9 | T1 | `src/tests/exclusive_wal.rs` | 8 | 1: pending |
| `fast_dml_slab_tests.blood` | 14 | T7 | `src/tests/fast_dml_slab.rs` | 14 |  |
| `fast_insert_tests.blood` | 14 | T7 | `src/tests/fast_insert.rs` | 14 |  |
| `fast_range_tests.blood` | 13 | T7 | `src/tests/fast_range.rs` | 2 | 11: pending |
| `ffi/ext_tests.blood` | 12 | - | - | 0 | 12: exercises the C interface, which is out of scope |
| `ffi_calls_tests.blood` | 8 | - | - | 0 | 8: exercises the C interface, which is out of scope |
| `ffi_tests.blood` | 18 | - | - | 0 | 18: exercises the C interface, which is out of scope |
| `fixtures_tests.blood` | 0 | T1 | `src/tests/fixtures.rs` | 0 |  |
| `fk_actions_tests.blood` | 21 | T5 | `src/tests/fk_actions.rs` | 21 |  |
| `fk_schema_tests.blood` | 9 | T5 | `src/tests/fk_schema.rs` | 9 |  |
| `frozen_compat_tests.blood` | 0 | T1 | `src/tests/frozen_compat.rs` | 0 |  |
| `fts5/batch_tests.blood` | 12 | T8 | `src/tests/fts5_batch.rs`, `src/tests/fts5_batch_dml.rs` | 12 |  |
| `fts5/bm25_tests.blood` | 6 | T8 | `src/tests/fts5_bm25.rs` | 6 |  |
| `fts5/fts5_tests.blood` | 21 | T8 | `src/tests/fts5_fts5.rs` | 21 |  |
| `fts5/match_empty_tests.blood` | 1 | T8 | `src/tests/fts5_match_empty.rs` | 1 |  |
| `fts5/update_tests.blood` | 4 | T8 | `src/tests/fts5_update.rs` | 4 |  |
| `functions/datetime_precision_tests.blood` | 1 | T3 | `src/tests/functions_datetime_precision.rs` | 1 |  |
| `functions/datetime_tests.blood` | 22 | T3 | `src/tests/functions_datetime.rs` | 22 |  |
| `functions/json1_tvf_tests.blood` | 16 | T3 | `src/tests/functions_json1_tvf.rs` | 16 |  |
| `h08_high_tests.blood` | 2 | T1 | `src/tests/h08_high.rs` | 2 |  |
| `index_build_tests.blood` | 10 | T2 | `src/tests/index_build.rs` | 10 |  |
| `index_scan_perf_tests.blood` | 14 | T8 | `src/tests/index_scan_perf.rs` | 13 | 1: pending |
| `layout_size_tests.blood` | 1 | T1 | `src/tests/layout_size.rs` | 1 |  |
| `layout_tests.blood` | 3 | T1 | `src/tests/layout.rs` | 3 |  |
| `malformed_tests.blood` | 14 | T1 | `src/tests/malformed.rs` | 14 |  |
| `mem_tests.blood` | 14 | T1 | `src/tests/mem.rs` | 14 |  |
| `memory_tests.blood` | 2 | T1 | `src/tests/memory.rs` | 0 | 2: pending |
| `neg_zero_tests.blood` | 1 | T1 | `src/tests/neg_zero.rs` | 1 |  |
| `node_edit_tests.blood` | 16 | T2 | `src/tests/node_edit.rs` | 16 |  |
| `ops_b7_tests.blood` | 24 | T5 | `src/tests/ops_b7.rs` | 24 |  |
| `orm_schema_tests.blood` | 34 | T5 | `src/tests/orm_schema.rs` | 34 |  |
| `over_tests.blood` | 10 | T3 | `src/tests/over.rs` | 10 |  |
| `overlay_tests.blood` | 14 | T1 | `src/tests/overlay.rs` | 14 |  |
| `ownership_tests.blood` | 5 | T1 | `src/tests/ownership.rs` | 5 |  |
| `pack_header_tests.blood` | 1 | T2 | `src/tests/pack_header.rs` | 1 |  |
| `page_edit_tests.blood` | 15 | T1 | `src/tests/page_edit.rs` | 15 |  |
| `pager_memo_tests.blood` | 9 | T1 | `src/tests/pager_memo.rs` | 9 |  |
| `pager_pool_tests.blood` | 52 | T1 | `src/tests/pager_pool.rs` | 52 |  |
| `perf_regress_tests.blood` | 4 | T8 | `src/tests/perf_regress.rs` | 4 |  |
| `point_scratch_tests.blood` | 7 | T2 | `src/tests/point_scratch.rs` | 7 |  |
| `poison_tests.blood` | 1 | T1 | `src/tests/poison.rs` | 1 |  |
| `pragma_bool_tests.blood` | 1 | T3 | `src/tests/pragma_bool.rs` | 1 |  |
| `prepared_write_tests.blood` | 11 | T6 | `src/tests/prepared_write.rs` | 11 |  |
| `query/fast_scan_tests.blood` | 38 | T4 | `src/tests/query_fast_scan.rs` | 37 | 1: pending |
| `query/group_scan_tests.blood` | 29 | T4 | `src/tests/query_group_scan.rs` | 29 |  |
| `query/join_multicol_tests.blood` | 5 | T4 | `src/tests/query_join_multicol.rs` | 5 |  |
| `query/join_untyped_tests.blood` | 6 | T4 | `src/tests/query_join_untyped.rs` | 6 |  |
| `query/pushdown_tests.blood` | 5 | T4 | `src/tests/query_pushdown.rs` | 5 |  |
| `query/relation_tests.blood` | 1 | T4 | `src/tests/query_relation.rs` | 1 |  |
| `query/subquery_tests.blood` | 7 | T4 | `src/tests/query_subquery.rs` | 7 |  |
| `query/topk_tests.blood` | 19 | T4 | `src/tests/query_topk.rs` | 19 |  |
| `query_pragma_tests.blood` | 2 | T3 | `src/tests/query_pragma.rs` | 2 |  |
| `query_tests.blood` | 48 | T4 | `src/tests/query.rs` | 48 |  |
| `real_edge_tests.blood` | 18 | T3 | `src/tests/real_edge.rs` | 17 | 1: pending |
| `resident_columns_tests.blood` | 2 | T1 | `src/tests/resident_columns.rs` | 2 |  |
| `resident_tests.blood` | 11 | T1 | `src/tests/resident.rs` | 4 | 7: pending |
| `rollback_tests.blood` | 4 | T6 | `src/tests/rollback.rs` | 4 |  |
| `round9_tests.blood` | 19 | T6 | `src/tests/round9.rs` | 19 |  |
| `schema/alter_tests.blood` | 12 | T5 | `src/tests/schema_alter.rs` | 12 |  |
| `schema/ddl_tests.blood` | 44 | T5 | `src/tests/schema_ddl.rs` | 44 |  |
| `schema/default_tests.blood` | 4 | T5 | `src/tests/schema_default.rs` | 4 |  |
| `schema/rename_tests.blood` | 5 | T5 | `src/tests/schema_rename.rs` | 5 |  |
| `schema/views_tests.blood` | 7 | T5 | `src/tests/schema_views.rs` | 7 |  |
| `schema_system_conflict_tests.blood` | 4 | T1 | `src/tests/schema_system_conflict.rs` | 4 |  |
| `seek_fast_tests.blood` | 32 | T2 | `src/tests/seek_fast.rs` | 32 |  |
| `session/pragma_tests.blood` | 5 | T6 | `src/tests/session_pragma.rs` | 5 |  |
| `session/schema_exec_tests.blood` | 4 | T6 | `src/tests/session_schema_exec.rs` | 4 |  |
| `session/statement_tests.blood` | 33 | T6 | `src/tests/session_statement.rs` | 31 | 2: pending |
| `session_tests.blood` | 23 | T6 | `src/tests/session.rs` | 23 |  |
| `sparse_writer_tests.blood` | 7 | T2 | `src/tests/sparse_writer.rs` | 7 |  |
| `spill_tests.blood` | 12 | T1 | `src/tests/spill.rs` | 12 |  |
| `sql/bind_tests.blood` | 1 | T3 | `src/tests/sql_bind.rs` | 1 |  |
| `sql/lexer_tests.blood` | 11 | T3 | `src/tests/sql_lexer.rs` | 10 | 1: pending |
| `sql_dropin_tests.blood` | 45 | T3 | `src/tests/sql_dropin.rs` | 43 | 2: pending |
| `stable_frames_tests.blood` | 2 | T1 | `src/tests/stable_frames.rs` | 2 |  |
| `storage/admit_tests.blood` | 24 | T1 | `src/tests/storage_admit.rs` | 24 |  |
| `storage/format_tests.blood` | 12 | T1 | `src/tests/storage_format.rs` | 12 |  |
| `storage/sidecar_mode_tests.blood` | 3 | T1 | `src/tests/storage_sidecar_mode.rs` | 3 |  |
| `storage/snapshot_guard_tests.blood` | 21 | T1 | `src/tests/storage_snapshot_guard.rs` | 21 |  |
| `storage/undo_journal_tests.blood` | 29 | T1 | `src/tests/storage_undo_journal.rs` | 29 |  |
| `storage/versions_tests.blood` | 15 | T1 | `src/tests/storage_versions.rs` | 15 |  |
| `storage/wal_tests.blood` | 16 | T1 | `src/tests/storage_wal.rs` | 16 |  |
| `storage/wal_write_tests.blood` | 24 | T1 | `src/tests/storage_wal_write.rs` | 24 |  |
| `storage/work_tests.blood` | 10 | T1 | `src/tests/storage_work.rs` | 10 |  |
| `storage_tests.blood` | 13 | T1 | `src/tests/storage.rs` | 13 |  |
| `tcl_parity_c_tests.blood` | 9 | T8 | `src/tests/tcl_parity_c.rs` | 9 |  |
| `tcl_parity_d_tests.blood` | 14 | T8 | `src/tests/tcl_parity_d.rs` | 14 |  |
| `tcl_parity_tests.blood` | 9 | T8 | `src/tests/tcl_parity.rs` | 8 | 1: pending |
| `transaction_tests.blood` | 37 | T6 | `src/tests/transaction.rs` | 36 | 1: pending |
| `tree/bulk_tests.blood` | 27 | T2 | `src/tests/tree_bulk.rs` | 27 |  |
| `tree/node_tests.blood` | 14 | T2 | `src/tests/tree_node.rs` | 14 |  |
| `tree_search_tests.blood` | 12 | T2 | `src/tests/tree_search.rs` | 12 |  |
| `tree_tests.blood` | 24 | T2 | `src/tests/tree.rs` | 24 |  |
| `trigger_tests.blood` | 41 | T7 | `src/tests/trigger.rs` | 41 |  |
| `trusted_writer_tests.blood` | 10 | T7 | `src/tests/trusted_writer.rs` | 10 |  |
| `vacuum_tests.blood` | 8 | T5 | `src/tests/vacuum.rs` | 8 |  |
| `wal_commit_tests.blood` | 7 | T1 | `src/tests/wal_commit.rs` | 7 |  |
| `wal_concurrency_tests.blood` | 43 | T1 | `src/tests/wal_concurrency.rs` | 43 |  |
| `wal_durability_tests.blood` | 8 | T1 | `src/tests/wal_durability.rs` | 8 |  |
| `wal_index_tests.blood` | 9 | T1 | `src/tests/wal_index.rs` | 9 |  |
| `wal_restart_tests.blood` | 14 | T1 | `src/tests/wal_restart.rs` | 14 |  |
| `wal_shm_rw_tests.blood` | 25 | T1 | `src/tests/wal_shm_rw.rs` | 24 | 1: pending |
| `window_tests.blood` | 3 | T3 | `src/tests/window.rs` | 3 |  |
| `write/fast_dml_tests.blood` | 88 | T7 | `src/tests/write_fast_dml.rs` | 76 | 12: pending |
| `write/mutation_tests.blood` | 61 | T7 | `src/tests/write_mutation.rs` | 61 |  |
| `write/upsert_tests.blood` | 14 | T7 | `src/tests/write_upsert.rs` | 14 |  |
| `write/view_tests.blood` | 5 | T7 | `src/tests/write_view.rs` | 5 |  |
| **total** | **1724** | | | **1624** | 39 out of scope |
<!-- tests:end -->

### Tests that are not ported

59 of these need the C interface of `pkg/bsqlite` (`ffi*`, `cabi/`). They stay out: `hsqlite` is a command, and exports no C functions. What the commands reach of the same code is tested through the other tests.

<!-- pending:begin -->
| Test | Blocked by |
|---|---|
| `b10e::b10e_ffi_ext_reports_pragma_trusted_schema_getter_and_setter_as_readonly_and_handles_readonly_opens` | C interface: BSQLITE_OPEN_CREATE |
| `concurrent_stmt::concurrent_abi_resident_fastselect_fastpoint_isolation_and_close_handle_busy_gate` | C interface: ChildCall |
| `concurrent_stmt::concurrent_abi_prepare_next_returns_abi_busy_5_on_active_busy_refusals` | C interface: ChildCall |
| `concurrent_stmt::concurrent_per_statement_sql_clock_survives_interleaved_reads_writes_and_real_clock_siblings` | C interface: ChildCall |
| `drain_batch::drain_range_batch_all_types_real_affinity_embedded_nul_2_byte_serial_alter_table_defaults_overflow` | C interface: abi_bind |
| `drain_batch::drain_range_batch_exact_byte_cap_canary_need_bytes_empty_text_and_row_byte_cap` | C interface: ChildCall |
| `drain_batch::drain_range_batch_multi_leaf_read_only_window_scan_rw_pooled_scan_and_partial_consume_dml_abi_busy` | C interface: ChildCall |
| `drain_batch::drain_index_batch_composite_non_unique_desc_re_bind_ro_rw_and_mid_batch_dml` | C interface: ChildCall |
| `drain_batch::drain_range_batch_corrupt_record_mid_batch_stops_cleanly_without_premature_error` | C interface: ChildCall |
| `drain_batch::drain_range_batch_bounded_proven_leaf_preserves_walk_last_on_same_connection_insert` | C interface: ChildCall |
| `drain_batch::drain_range_batch_drain_index_batch_wal_mode_with_uncheckpointed_committed_frames` | C interface: ChildCall |
| `drain_batch::drain_range_batch_bounded_pooled_leaf_without_cached_seeklayout_falls_back_cleanly` | C interface: ChildCall |
| `drain_batch::drain_range_batch_partial_rewind_preserves_traversal_on_unchanged_snapshot_and_re_seeks_on_dml` | C interface: ChildCall |
| `drain_batch::drain_index_batch_rejected_phase_b_lookup_rolls_back_speculative_request_and_leaf_memo` | C interface: ChildCall |
| `drain_batch::drain_range_batch_leaf_boundary_rewind_refunds_unconsumed_popped_leaf_on_eviction` | C interface: ChildCall |
| `drain_batch::drain_range_batch_3_leaf_partial_rewind_lifo_leaf_boundary_refund_and_malformed_divider` | C interface: ChildCall |
| `ergonomics::database_satisfies_std_portable_and_open_memory_rw_creates_a_writable_private_db` | uses assert_database_portable: Blood's std.Portable has no Rust counterpart |
| `exclusive_wal::exclusive_wal_try_step_fast_dml_returns_done_when_wal_is_pinned_and_skip_when_wal_is_absent` | C interface: ChildCall |
| `fast_range::fastrange_shapes_types_boundaries_and_mid_range_reset_match_fast_paths_1_0` | uses w8_run_range_shapes: C interface: ChildCall |
| `fast_range::fastrange_type_coercion_null_int_real_text_blob_and_out_of_range_stale_ffi_handles` | C interface: ChildCall |
| `fast_range::concurrent_sibling_fastrange_writer_matches_fast_paths_1_0` | uses w8_run_concurrent: C interface: ChildCall |
| `fast_range::in_tx_fast_dml_constraint_failure_returning_and_counters_match_fast_paths_1_0` | uses w8_check_dml_and_returning: C interface: ChildCall |
| `fast_range::indexint2_resident_resume_multi_leaf_shapes_limit_and_null_real_overflow_bail_match_fast_paths_1_0` | C interface: BAS_FLAG_RESET_FIRST |
| `fast_range::indexint2_mid_batch_dml_sibling_lookup_reset_and_mixed_drain_match_fast_paths_1_0` | C interface: ChildCall |
| `fast_range::indexint2_4096_byte_refill_composite_binds_real_affinity_and_text_bail_match_fast_paths_1_0` | C interface: ChildCall |
| `fast_range::fastrangesum_resident_sum_count_over_rowid_ranges_matches_fast_paths_1_0` | C interface: ChildCall |
| `fast_range::fastrangesum_3_level_tree_resident_gates_and_corrupt_bailout` | C interface: ChildCall |
| `fast_range::multi_shape_fastrangesum_fastrange_and_indexint2_match_fast_paths_1_0` | C interface: ChildCall |
| `fast_range::frame_layout_local_caches_all_local_leaf_proof_for_resident_count` | C interface: ChildCall |
| `index_scan_perf::count_predicates_affinity_collation_clauses_partial_index_and_stale_dangling_index_safety` | uses rs_scope: C interface: claim_db |
| `memory::a_private_volume_writes_spills_unwinds_indexes_vacuums_and_exports_with_no_file_service_call` | uses mm_export: C interface: export_volume |
| `memory::an_abi_private_volume_steps_resets_finishes_exports_and_reopens_with_no_mount_or_file_service_call` | C interface: ChildCall |
| `real_edge::try_pop_range_buf_and_bas_finish_gate_enforce_drain_buf_is_int2_c124` | C interface: opens the statement behind a C handle |
| `resident::a_private_volume_steps_warm_point_reads_without_mounting_and_falls_back_exactly` | C interface: ChildCall |
| `resident::a_private_volume_falls_back_on_overflow_rows_and_cold_pages_and_still_answers_exactly` | C interface: ChildCall |
| `resident::a_refused_resident_overflow_seek_keeps_the_leaf_memo_so_the_mounted_retry_pays_the_full_descent` | C interface: ChildCall |
| `resident::an_image_volume_reader_steps_resident_and_a_statement_never_steps_on_another_connection` | C interface: ChildCall |
| `resident::unseekable_bound_rowids_answer_done_resident_with_no_file` | C interface: ChildCall |
| `resident::a_private_volume_steps_two_to_eight_column_point_projections_resident_and_resets_and_finishes_them_unmounted` | C interface: ChildCall |
| `resident::a_refused_point_projection_leaves_its_seek_untraced_and_a_cold_pool_splits_answers_between_resident_and_mounted` | C interface: ChildCall |
| `sql_dropin::dropin_changes_ffi_getters` | C interface: c_bs_changes |
| `sql_dropin::dropin_audit_a6_ffi_counter_getters_gate_busy_and_poison` | C interface: c_bs_changes |
| `tcl_parity::tcl_parity_leading_colon_named_parameters_explain_with_params_and_parenthesized_glob` | C interface: BSQLITE_OPEN_CREATE |
| `transaction::transaction_savepoint_rollback_preserves_write_txn_state_across_memory_delete_and_wal` | uses check_savepoint_txn_state: C interface: BSQLITE_OPEN_CREATE |
| `wal_shm_rw::wal_shm_map_another_package_can_read_a_borrowed_map_but_cannot_project_either_database_field` | runs the Blood compiler to check Blood's field visibility |
| `write_fast_dml::mu_account_ints_guards_and_fast_append_ints_match_sql_semantics` | C interface: ChildCall |
| `write_fast_dml::cached_join_cached_alt_fk_5_between_point_and_empty_range_exit` | C interface: ChildCall |
| `write_fast_dml::drain_stored_cursor_at_overflow_guards_and_reenter_reader_child_stale_catalog_check` | C interface: BAS_FLAG_EAGER_DONE |
| `write_fast_dml::point_pack_payload_direct_positive_and_negative_direct_call_checks` | C interface: point_pack_payload_direct |
| `write_fast_dml::point_pack_payload_direct_handles_2_byte_serial_types_and_rejects_overlong_or_3_byte` | C interface: point_pack_payload_direct |
| `write_fast_dml::verify_seek_page_slow_branch_non_contiguous_and_freeblock_parity_plus_eviction_point_pack` | C interface: finish_single_resident |
| `write_fast_dml::write_binding_bytes_slot_savepoint_cow_on_private_known_slot_and_rollback_batch_point` | C interface: BAS_FLAG_RESET_FIRST |
| `write_fast_dml::reader_rollback_batch_reload_ddl_wal_transition_and_busy_latch` | C interface: BAS_FLAG_RESET_FIRST |
| `write_fast_dml::zero_byte_virtual_reload_on_warmed_writer_and_wal_refresh_error_lock_cleanup` | C interface: BAS_FLAG_RESET_FIRST |
| `write_fast_dml::open_memory_inline_12_byte_page_1_header_patch_matches_encode_head_guards_rollback_and_bypasses_non_counter_edits` | uses fdt_export: C interface: export_volume |
| `write_fast_dml::open_memory_lazy_memory_dirty_flushes_on_resize_pool_fork_frame_steal_read_run_export_volume_vacuum_and_preserves_rollba` | uses fdt_export: C interface: export_volume |
| `write_fast_dml::fast_append_ints_encodes_8_column_rows_across_all_integer_widths_and_rejects_ncols_above_8` | C interface: ChildCall |
| `query_fast_scan::without_rowid_fastpoint_matches_full_scan_across_asc_desc_interior_pages_coercion_and_collations` | C interface: close_handle |
| `session_statement::fast_range_serves_bound_and_literal_rowid_ranges_with_affinity_overflow_reverse_and_limit` | C interface: abi_integer |
| `session_statement::abi_trusted_schema_preserves_diagnostics_skips_sql_lease_and_ticks_semantics_only_on_change` | C interface: BSQLITE_OPEN_CREATE |
| `sql_lexer::keyed_registry_handles_open_prepare_step_and_retire_cleanly` | C interface: ChildCall |
<!-- pending:end -->
