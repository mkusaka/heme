# hsqlite engine

Port of Blood's `pkg/bsqlite` to Rust. Crate: `crates/heme-sqlite-engine`. It is meant to replace `rusqlite` in `crates/heme-sqlite`.

## Status

- Every file the CLI can reach is translated.
- 1,395 of the 1,644 upstream tests in scope are ported and run. The Test map lists the other 249 with the reason for each.
- **Writes and recovery are not verified.** The missing tests include power loss, I/O errors and lock races. They need simulated file systems that are not ported yet. Do not use the crate on real databases.
- Not done yet: checked arithmetic for every value read from a file, comparison with the Blood binary, a separate `integrity_check` and exchange test with `sqlite3`, and speed and memory measurements.
- `hsqlite` still uses `rusqlite`, and must until the points above are done.

## Scope

The CLI enters the engine at `execute_script_stdio` (plus `error_text` and `plan_text`). A name-based call graph from there marks the following as unreachable, and they are not ported:

| Part | Why |
|---|---|
| `ffi*`, `cabi/` | C interface. Only the constants, the statement gate and small helpers other files use are ported, in `src/session/gate.rs`. |
| `oracle/` | Programs that compare Blood with `sqlite3`. |
| `storage/trace.blood` | A simulated disk used only by tests. |

The call graph matches names, not types, so it can call an unreachable function reachable, but not the reverse. Some unreachable functions in ported files are kept because the upstream tests call them.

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

- `Session::catalog` is an `Arc<Catalog>`, because Blood lends the catalog while the session is edited.
- Connection tags come from a counter instead of a heap address.
- `defer` and `errdefer` became closures or guards.

Blood traps on integer overflow. Rust does so only with `overflow-checks`, so the release profile needs this in the root `Cargo.toml`:

```toml
[profile.release.package.heme-sqlite-engine]
overflow-checks = true
```

Replacements in `rt`:

| Blood `std` | Rust |
|---|---|
| Decimal float parser | `str::parse`. Blood documents the same grammar and rounding. |
| SIMD byte searches | portable loops; not measured yet |
| Read-write shared map registry | `Arc` and `Weak` around one mapping |

## Lints

The crate allows the style lints that ask for a different arithmetic or control flow than Blood's (see `src/lib.rs`). Some of them would change results: `manual_is_multiple_of` answers instead of trapping on a zero divisor, and `manual_div_ceil` cannot overflow. Only rewrites that keep the meaning were applied: parentheses, `matches!` to `is_some` and its relatives, nested `if`, `mem::take`, redundant borrows and returns. By hand:

- An initial value the compiler proved unread became a late initialization.
- `n >= 0` on an unsigned `n` became `true`, and `x != x` became `is_nan()`.
- A `while` that always returned became an `if`.

## Remaining work

1. Port the simulated disk, the fault-injecting file systems and the choice tape, then the tests that need them.
2. Use checked arithmetic for lengths, offsets, page numbers and counts read from files, and test broken databases.
3. Compare with the Blood binary and with `sqlite3`, both ways, with `integrity_check` after every write.
4. Measure CPU time and peak memory against Blood.

## Port map

<!-- port:begin -->
| Blood file | Lines | Rust file | Lines | State |
|---|---:|---|---:|---|
| `cabi/abi.blood` | 263 | - | | out of scope |
| `database.blood` | 797 | `src/database.rs` | 1421 | translated |
| `error.blood` | 102 | `src/error.rs` | 124 | translated |
| `ffi.blood` | 954 | - | | out of scope |
| `ffi/bind.blood` | 864 | - | | out of scope |
| `ffi/calls.blood` | 1097 | - | | out of scope |
| `ffi/ext.blood` | 651 | - | | out of scope |
| `ffi/getters.blood` | 153 | - | | out of scope |
| `ffi/registry.blood` | 322 | - | | out of scope |
| `ffi/volume.blood` | 42 | - | | out of scope |
| `fixtures.blood` | 40 | - | | test data, moves with the tests |
| `fts5/batch.blood` | 118 | `src/fts5/batch.rs` | 273 | translated |
| `fts5/dml_match.blood` | 1119 | `src/fts5/dml_match.rs` | 1811 | translated |
| `fts5/fts5.blood` | 1103 | `src/fts5/fts5.rs` | 1834 | translated |
| `fts5/porter.blood` | 405 | `src/fts5/porter.rs` | 954 | translated |
| `fts5/query.blood` | 999 | `src/fts5/query.rs` | 1629 | translated |
| `fts5/segment.blood` | 1092 | `src/fts5/segment.rs` | 1745 | translated |
| `fts5/tombstone.blood` | 243 | `src/fts5/tombstone.rs` | 361 | translated |
| `functions/datetime.blood` | 1127 | `src/functions/datetime.rs` | 1618 | translated |
| `functions/json1.blood` | 908 | `src/functions/json1.rs` | 1332 | translated |
| `functions/json1/eval.blood` | 820 | `src/functions/json1/eval.rs` | 1211 | translated |
| `functions/json1/path_ops.blood` | 765 | `src/functions/json1/path_ops.rs` | 1402 | translated |
| `functions/json1/tvf.blood` | 460 | `src/functions/json1/tvf.rs` | 720 | translated |
| `functions/scalar.blood` | 1045 | `src/functions/scalar.rs` | 1623 | translated |
| `functions/scalar/format.blood` | 1028 | `src/functions/scalar/format.rs` | 1615 | translated |
| `memory.blood` | 183 | `src/memory.rs` | 298 | translated |
| `oracle/acid/edges.blood` | 932 | - | | out of scope |
| `oracle/acid/kill_matrix.blood` | 1066 | - | | out of scope |
| `oracle/acid/main.blood` | 1033 | - | | out of scope |
| `output.blood` | 405 | `src/output.rs` | 606 | translated |
| `query.blood` | 749 | `src/query.rs` | 1468 | translated |
| `query/aggregate.blood` | 786 | `src/query/aggregate.rs` | 1222 | translated |
| `query/aggregate/finish.blood` | 807 | `src/query/aggregate/finish.rs` | 1314 | translated |
| `query/compound.blood` | 501 | `src/query/compound.rs` | 894 | translated |
| `query/ctes.blood` | 289 | `src/query/ctes.rs` | 460 | translated |
| `query/exec.blood` | 1240 | `src/query/exec.rs` | 2085 | translated |
| `query/fast_scan.blood` | 1304 | `src/query/fast_scan.rs` | 2514 | translated |
| `query/fast_scan/agg.blood` | 1218 | `src/query/fast_scan/agg.rs` | 2313 | translated |
| `query/group_scan.blood` | 539 | `src/query/group_scan.rs` | 915 | translated |
| `query/index.blood` | 632 | `src/query/index.rs` | 1072 | translated |
| `query/index/access.blood` | 676 | `src/query/index/access.rs` | 1299 | translated |
| `query/index/plan.blood` | 1072 | `src/query/index/plan.rs` | 1807 | translated |
| `query/index/seek.blood` | 1354 | `src/query/index/seek.rs` | 2265 | translated |
| `query/join.blood` | 1669 | `src/query/join.rs` | 3039 | translated |
| `query/join/plan.blood` | 1112 | `src/query/join/plan.rs` | 2230 | translated |
| `query/join/probe.blood` | 1098 | `src/query/join/probe.rs` | 2080 | translated |
| `query/join/scan.blood` | 1282 | `src/query/join/scan.rs` | 2596 | translated |
| `query/local_scan.blood` | 940 | `src/query/local_scan.rs` | 1620 | translated |
| `query/relation.blood` | 1145 | `src/query/relation.rs` | 1921 | translated |
| `query/results.blood` | 625 | `src/query/results.rs` | 1052 | translated |
| `query/results/project.blood` | 631 | `src/query/results/project.rs` | 1056 | translated |
| `query/subquery.blood` | 2829 | `src/query/subquery.rs` | 5192 | translated |
| `query/subquery/bind.blood` | 1329 | `src/query/subquery/bind.rs` | 2566 | translated |
| `query/subquery/row_set.blood` | 895 | `src/query/subquery/row_set.rs` | 1844 | translated |
| `query/topk.blood` | 963 | `src/query/topk.rs` | 1771 | translated |
| `query/window/eval.blood` | 1349 | `src/query/window/eval.rs` | 2379 | translated |
| `query/window/frame.blood` | 389 | `src/query/window/frame.rs` | 703 | translated |
| `query/window/parse.blood` | 566 | `src/query/window/parse.rs` | 932 | translated |
| `real.blood` | 151 | `src/real.rs` | 264 | translated |
| `schema.blood` | 975 | `src/schema.rs` | 1639 | translated |
| `schema/alter.blood` | 313 | `src/schema/alter.rs` | 530 | translated |
| `schema/alter_rows.blood` | 142 | `src/schema/alter_rows.rs` | 244 | translated |
| `schema/catalog.blood` | 172 | `src/schema/catalog.rs` | 390 | translated |
| `schema/ddl.blood` | 1043 | `src/schema/ddl.rs` | 1751 | translated |
| `schema/fk/actions.blood` | 530 | `src/schema/fk/actions.rs` | 947 | translated |
| `schema/fk/check.blood` | 266 | `src/schema/fk/check.rs` | 476 | translated |
| `schema/fk/ddl.blood` | 117 | `src/schema/fk/ddl.rs` | 232 | translated |
| `schema/fk/debt.blood` | 855 | `src/schema/fk/debt.rs` | 1416 | translated |
| `schema/fk/schema.blood` | 195 | `src/schema/fk/schema.rs` | 397 | translated |
| `schema/generated.blood` | 324 | `src/schema/generated.rs` | 533 | translated |
| `schema/introspect.blood` | 564 | `src/schema/introspect.rs` | 941 | translated |
| `schema/name_sites.blood` | 168 | `src/schema/name_sites.rs` | 368 | translated |
| `schema/rename.blood` | 243 | `src/schema/rename.rs` | 478 | translated |
| `schema/views.blood` | 100 | `src/schema/views.rs` | 192 | translated |
| `session.blood` | 874 | `src/session.rs` | 1587 | translated |
| `session/control.blood` | 919 | `src/session/control.rs` | 1455 | translated |
| `session/pragma.blood` | 398 | `src/session/pragma.rs` | 784 | translated |
| `session/pull.blood` | 881 | `src/session/pull.rs` | 1777 | translated |
| `session/pull/batch.blood` | 1034 | `src/session/pull/batch.rs` | 1893 | translated |
| `session/pull/cursor.blood` | 881 | `src/session/pull/cursor.rs` | 1703 | translated |
| `session/schema_exec.blood` | 847 | `src/session/schema_exec.rs` | 1467 | translated |
| `session/statement.blood` | 890 | `src/session/statement.rs` | 1668 | translated |
| `session/statement/exec.blood` | 977 | `src/session/statement/exec.rs` | 1580 | translated |
| `session/writer.blood` | 1029 | `src/session/writer.rs` | 1701 | translated |
| `sql.blood` | 964 | `src/sql.rs` | 1623 | translated |
| `sql/bind.blood` | 1326 | `src/sql/bind.rs` | 2195 | translated |
| `sql/clauses.blood` | 860 | `src/sql/clauses.rs` | 1639 | translated |
| `sql/eval.blood` | 330 | `src/sql/eval.rs` | 543 | translated |
| `sql/expr.blood` | 900 | `src/sql/expr.rs` | 1558 | translated |
| `sql/lexer.blood` | 293 | `src/sql/lexer.rs` | 460 | translated |
| `sql/parameters.blood` | 193 | `src/sql/parameters.rs` | 397 | translated |
| `sql/slots.blood` | 503 | `src/sql/slots.rs` | 889 | translated |
| `storage/admit.blood` | 1477 | `src/storage/admit.rs` | 2466 | translated |
| `storage/admit/catalog.blood` | 1050 | `src/storage/admit/catalog.rs` | 1880 | translated |
| `storage/admit/index.blood` | 166 | `src/storage/admit/index.rs` | 272 | translated |
| `storage/format.blood` | 404 | `src/storage/format.rs` | 513 | translated |
| `storage/pager.blood` | 1022 | `src/storage/pager.rs` | 1831 | translated |
| `storage/pager/sidecars.blood` | 1035 | `src/storage/pager/sidecars.rs` | 1689 | translated |
| `storage/pool.blood` | 662 | `src/storage/pool.rs` | 1048 | translated |
| `storage/pool/pages.blood` | 671 | `src/storage/pool/pages.rs` | 1136 | translated |
| `storage/snapshot_guard.blood` | 890 | `src/storage/snapshot_guard.rs` | 1405 | translated |
| `storage/snapshot_guard/acquire.blood` | 843 | `src/storage/snapshot_guard/acquire.rs` | 1219 | translated |
| `storage/snapshot_guard/pin.blood` | 807 | `src/storage/snapshot_guard/pin.rs` | 1233 | translated |
| `storage/space.blood` | 329 | `src/storage/space.rs` | 525 | translated |
| `storage/trace.blood` | 157 | - | | test support, see Test map |
| `storage/undo_journal.blood` | 1096 | `src/storage/undo_journal.rs` | 1691 | translated |
| `storage/versions.blood` | 706 | `src/storage/versions.rs` | 1068 | translated |
| `storage/versions/seal.blood` | 868 | `src/storage/versions/seal.rs` | 1353 | translated |
| `storage/wal.blood` | 990 | `src/storage/wal.rs` | 1411 | translated |
| `storage/wal_write.blood` | 760 | `src/storage/wal_write.rs` | 1088 | translated |
| `storage/wal_write/checkpoint.blood` | 691 | `src/storage/wal_write/checkpoint.rs` | 1122 | translated |
| `storage/work.blood` | 1161 | `src/storage/work.rs` | 1793 | translated |
| `tree.blood` | 357 | `src/tree.rs` | 666 | translated |
| `tree/access.blood` | 531 | `src/tree/access.rs` | 988 | translated |
| `tree/balance.blood` | 621 | `src/tree/balance.rs` | 1059 | translated |
| `tree/btree.blood` | 922 | `src/tree/btree.rs` | 1361 | translated |
| `tree/btree/seek.blood` | 921 | `src/tree/btree/seek.rs` | 1854 | translated |
| `tree/bulk.blood` | 643 | `src/tree/bulk.rs` | 1145 | translated |
| `tree/bulk/build.blood` | 994 | `src/tree/bulk/build.rs` | 1504 | translated |
| `tree/bulk/compact.blood` | 716 | `src/tree/bulk/compact.rs` | 1114 | translated |
| `tree/bulk/pack.blood` | 112 | `src/tree/bulk/pack.rs` | 176 | translated |
| `tree/cursor.blood` | 338 | `src/tree/cursor.rs` | 528 | translated |
| `tree/lists.blood` | 198 | `src/tree/lists.rs` | 375 | translated |
| `tree/lookup.blood` | 765 | `src/tree/lookup.rs` | 1285 | translated |
| `tree/mutate.blood` | 1103 | `src/tree/mutate.rs` | 2222 | translated |
| `tree/node.blood` | 1105 | `src/tree/node.rs` | 1753 | translated |
| `tree/node/edit.blood` | 1262 | `src/tree/node/edit.rs` | 2683 | translated |
| `value.blood` | 885 | `src/value.rs` | 1287 | translated |
| `write/autoinc.blood` | 418 | `src/write/autoinc.rs` | 587 | translated |
| `write/drain.blood` | 161 | `src/write/drain.rs` | 321 | translated |
| `write/fast_dml.blood` | 1326 | `src/write/fast_dml.rs` | 2408 | translated |
| `write/fast_dml/insert_emit.blood` | 967 | `src/write/fast_dml/insert_emit.rs` | 2151 | translated |
| `write/fast_dml/insert_stage.blood` | 1117 | `src/write/fast_dml/insert_stage.rs` | 2233 | translated |
| `write/fast_dml/update_checked.blood` | 1083 | `src/write/fast_dml/update_checked.rs` | 2213 | translated |
| `write/mutation.blood` | 1160 | `src/write/mutation.rs` | 2201 | translated |
| `write/mutation/apply.blood` | 1176 | `src/write/mutation/apply.rs` | 2358 | translated |
| `write/mutation/exec.blood` | 1193 | `src/write/mutation/exec.rs` | 2334 | translated |
| `write/subquery.blood` | 711 | `src/write/subquery.rs` | 1407 | translated |
| `write/trigger/bind.blood` | 804 | `src/write/trigger/bind.rs` | 1727 | translated |
| `write/trigger/events.blood` | 610 | `src/write/trigger/events.rs` | 1106 | translated |
| `write/trigger/parse.blood` | 315 | `src/write/trigger/parse.rs` | 596 | translated |
| `write/trigger/run.blood` | 623 | `src/write/trigger/run.rs` | 1200 | translated |
| `write/upsert.blood` | 677 | `src/write/upsert.rs` | 1149 | translated |
| `write/upsert/apply.blood` | 656 | `src/write/upsert/apply.rs` | 1358 | translated |
| `write/view.blood` | 356 | `src/write/view.rs` | 814 | translated |
| **ported files** | **101419** | | **177809** | |
<!-- port:end -->

## Test map

Each Blood `test` is one Rust test with the same inputs and assertions. Differences:

- Blood's `MemFs` is a private temporary directory. A test that reaches a path outside its own directory fails.
- `size_of::<ExprNode>()` may be at most 72. Blood asserts exactly 72, which is its own layout. The test guards against growth, and Rust packs the node into 56.
- Tests that call `sqlite3` turn off `persist_wal` first. The build macOS ships leaves `-wal` and `-shm` behind on close, and stock SQLite does not.

<!-- tests:begin -->
| Blood test file | Tests | Unit | Rust file | Ported | Not ported |
|---|---:|---|---|---:|---|
| `arena_tests.blood` | 4 | T1 | `src/tests/arena.rs` | 4 |  |
| `b10e_tests.blood` | 4 | T1 | `src/tests/b10e.rs` | 3 | 1: pending |
| `bulk_b8_tests.blood` | 17 | T2 | `src/tests/bulk_b8.rs` | 13 | 4: pending |
| `cabi/abi_tests.blood` | 1 | - | - | 0 | 1: exercises the C interface, which is out of scope |
| `cache_size_tests.blood` | 4 | T1 | `src/tests/cache_size.rs` | 4 |  |
| `concurrent_stmt_tests.blood` | 19 | T6 | `src/tests/concurrent_stmt.rs` | 16 | 3: pending |
| `conflict_tests.blood` | 13 | T6 | `src/tests/conflict.rs` | 13 |  |
| `connection_tests.blood` | 6 | T6 | `src/tests/connection.rs` | 5 | 1: pending |
| `disk_full_tests.blood` | 9 | T1 | `src/tests/disk_full.rs` | 1 | 8: pending |
| `dml_counters_tests.blood` | 10 | T6 | `src/tests/dml_counters.rs` | 10 |  |
| `drain_batch_tests.blood` | 12 | T6 | `src/tests/drain_batch.rs` | 0 | 12: pending |
| `dst_cut_tests.blood` | 3 | T1 | `src/tests/dst_cut.rs` | 0 | 3: pending |
| `dst_regress_tests.blood` | 15 | T1 | `src/tests/dst_regress.rs` | 1 | 14: pending |
| `durability_audit_tests.blood` | 13 | T1 | `src/tests/durability_audit.rs` | 10 | 3: pending |
| `ergonomics_tests.blood` | 16 | T6 | `src/tests/ergonomics.rs` | 10 | 6: pending |
| `exclusive_wal_tests.blood` | 9 | T1 | `src/tests/exclusive_wal.rs` | 7 | 2: pending |
| `fast_dml_slab_tests.blood` | 14 | T7 | `src/tests/fast_dml_slab.rs` | 8 | 6: pending |
| `fast_insert_tests.blood` | 14 | T7 | `src/tests/fast_insert.rs` | 12 | 2: pending |
| `fast_range_tests.blood` | 13 | T7 | `src/tests/fast_range.rs` | 2 | 11: pending |
| `ffi/ext_tests.blood` | 12 | - | - | 0 | 12: exercises the C interface, which is out of scope |
| `ffi_calls_tests.blood` | 8 | - | - | 0 | 8: exercises the C interface, which is out of scope |
| `ffi_tests.blood` | 18 | - | - | 0 | 18: exercises the C interface, which is out of scope |
| `fk_actions_tests.blood` | 21 | T5 | `src/tests/fk_actions.rs` | 21 |  |
| `fk_schema_tests.blood` | 9 | T5 | `src/tests/fk_schema.rs` | 9 |  |
| `frozen_compat_tests.blood` | 0 | T1 | `src/tests/frozen_compat.rs` | 0 |  |
| `fts5/batch_tests.blood` | 7 | T8 | `src/tests/fts5_batch.rs` | 7 |  |
| `fts5/fts5_tests.blood` | 28 | T8 | `src/tests/fts5_fts5.rs` | 21 | 7: pending |
| `functions/datetime_tests.blood` | 19 | T3 | `src/tests/functions_datetime.rs` | 18 | 1: pending |
| `functions/json1_tvf_tests.blood` | 16 | T3 | `src/tests/functions_json1_tvf.rs` | 8 | 8: pending |
| `h08_high_tests.blood` | 2 | T1 | `src/tests/h08_high.rs` | 0 | 2: pending |
| `index_build_tests.blood` | 9 | T2 | `src/tests/index_build.rs` | 9 |  |
| `index_scan_perf_tests.blood` | 14 | T8 | `src/tests/index_scan_perf.rs` | 12 | 2: pending |
| `layout_size_tests.blood` | 1 | T1 | `src/tests/layout_size.rs` | 1 |  |
| `layout_tests.blood` | 3 | T1 | `src/tests/layout.rs` | 3 |  |
| `malformed_tests.blood` | 14 | T1 | `src/tests/malformed.rs` | 14 |  |
| `mem_tests.blood` | 14 | T1 | `src/tests/mem.rs` | 14 |  |
| `memory_tests.blood` | 2 | T1 | `src/tests/memory.rs` | 0 | 2: pending |
| `node_edit_tests.blood` | 18 | T2 | `src/tests/node_edit.rs` | 17 | 1: pending |
| `ops_b7_tests.blood` | 24 | T5 | `src/tests/ops_b7.rs` | 23 | 1: pending |
| `orm_schema_tests.blood` | 34 | T5 | `src/tests/orm_schema.rs` | 34 |  |
| `over_tests.blood` | 10 | T3 | `src/tests/over.rs` | 10 |  |
| `overlay_tests.blood` | 14 | T1 | `src/tests/overlay.rs` | 14 |  |
| `ownership_tests.blood` | 5 | T1 | `src/tests/ownership.rs` | 5 |  |
| `pack_header_tests.blood` | 1 | T2 | `src/tests/pack_header.rs` | 1 |  |
| `page_edit_tests.blood` | 15 | T1 | `src/tests/page_edit.rs` | 15 |  |
| `pager_memo_tests.blood` | 9 | T1 | `src/tests/pager_memo.rs` | 8 | 1: pending |
| `pager_pool_tests.blood` | 52 | T1 | `src/tests/pager_pool.rs` | 39 | 13: pending |
| `perf_regress_tests.blood` | 4 | T8 | `src/tests/perf_regress.rs` | 4 |  |
| `point_scratch_tests.blood` | 7 | T2 | `src/tests/point_scratch.rs` | 6 | 1: pending |
| `poison_tests.blood` | 1 | T1 | `src/tests/poison.rs` | 0 | 1: pending |
| `pragma_bool_tests.blood` | 1 | T3 | `src/tests/pragma_bool.rs` | 1 |  |
| `prepared_write_tests.blood` | 11 | T6 | `src/tests/prepared_write.rs` | 8 | 3: pending |
| `query/fast_scan_tests.blood` | 38 | T4 | `src/tests/query_fast_scan.rs` | 36 | 2: pending |
| `query/group_scan_tests.blood` | 29 | T4 | `src/tests/query_group_scan.rs` | 28 | 1: pending |
| `query/join_multicol_tests.blood` | 5 | T4 | `src/tests/query_join_multicol.rs` | 5 |  |
| `query/join_untyped_tests.blood` | 6 | T4 | `src/tests/query_join_untyped.rs` | 6 |  |
| `query/subquery_tests.blood` | 2 | T4 | `src/tests/query_subquery.rs` | 2 |  |
| `query/topk_tests.blood` | 19 | T4 | `src/tests/query_topk.rs` | 16 | 3: pending |
| `query_pragma_tests.blood` | 2 | T3 | `src/tests/query_pragma.rs` | 2 |  |
| `query_tests.blood` | 48 | T4 | `src/tests/query.rs` | 48 |  |
| `real_edge_tests.blood` | 18 | T3 | `src/tests/real_edge.rs` | 17 | 1: pending |
| `resident_columns_tests.blood` | 2 | T1 | `src/tests/resident_columns.rs` | 2 |  |
| `resident_tests.blood` | 11 | T1 | `src/tests/resident.rs` | 4 | 7: pending |
| `rollback_tests.blood` | 4 | T6 | `src/tests/rollback.rs` | 3 | 1: pending |
| `round9_tests.blood` | 19 | T6 | `src/tests/round9.rs` | 19 |  |
| `schema/alter_tests.blood` | 11 | T5 | `src/tests/schema_alter.rs` | 11 |  |
| `schema/ddl_tests.blood` | 43 | T5 | `src/tests/schema_ddl.rs` | 43 |  |
| `schema/default_tests.blood` | 4 | T5 | `src/tests/schema_default.rs` | 2 | 2: pending |
| `schema/rename_tests.blood` | 5 | T5 | `src/tests/schema_rename.rs` | 5 |  |
| `schema/views_tests.blood` | 7 | T5 | `src/tests/schema_views.rs` | 7 |  |
| `seek_fast_tests.blood` | 32 | T2 | `src/tests/seek_fast.rs` | 32 |  |
| `session/pragma_tests.blood` | 5 | T6 | `src/tests/session_pragma.rs` | 5 |  |
| `session/statement_tests.blood` | 33 | T6 | `src/tests/session_statement.rs` | 31 | 2: pending |
| `session_tests.blood` | 23 | T6 | `src/tests/session.rs` | 22 | 1: pending |
| `sparse_writer_tests.blood` | 8 | T2 | `src/tests/sparse_writer.rs` | 8 |  |
| `spill_tests.blood` | 12 | T1 | `src/tests/spill.rs` | 5 | 7: pending |
| `sql/lexer_tests.blood` | 11 | T3 | `src/tests/sql_lexer.rs` | 10 | 1: pending |
| `sql_dropin_tests.blood` | 41 | T3 | `src/tests/sql_dropin.rs` | 32 | 9: pending |
| `stable_frames_tests.blood` | 2 | T1 | `src/tests/stable_frames.rs` | 0 | 2: pending |
| `storage/admit_tests.blood` | 22 | T1 | `src/tests/storage_admit.rs` | 22 |  |
| `storage/format_tests.blood` | 12 | T1 | `src/tests/storage_format.rs` | 12 |  |
| `storage/snapshot_guard_tests.blood` | 21 | T1 | `src/tests/storage_snapshot_guard.rs` | 13 | 8: pending |
| `storage/undo_journal_tests.blood` | 25 | T1 | `src/tests/storage_undo_journal.rs` | 16 | 9: pending |
| `storage/versions_tests.blood` | 15 | T1 | `src/tests/storage_versions.rs` | 14 | 1: pending |
| `storage/wal_tests.blood` | 16 | T1 | `src/tests/storage_wal.rs` | 16 |  |
| `storage/wal_write_tests.blood` | 24 | T1 | `src/tests/storage_wal_write.rs` | 9 | 15: pending |
| `storage/work_tests.blood` | 10 | T1 | `src/tests/storage_work.rs` | 9 | 1: pending |
| `storage_tests.blood` | 13 | T1 | `src/tests/storage.rs` | 13 |  |
| `tcl_parity_c_tests.blood` | 9 | T8 | `src/tests/tcl_parity_c.rs` | 9 |  |
| `tcl_parity_d_tests.blood` | 14 | T8 | `src/tests/tcl_parity_d.rs` | 14 |  |
| `tcl_parity_tests.blood` | 9 | T8 | `src/tests/tcl_parity.rs` | 8 | 1: pending |
| `transaction_tests.blood` | 37 | T6 | `src/tests/transaction.rs` | 29 | 8: pending |
| `tree/bulk/pack_tests.blood` | 6 | T2 | `src/tests/tree_bulk_pack.rs` | 6 |  |
| `tree/bulk_tests.blood` | 27 | T2 | `src/tests/tree_bulk.rs` | 24 | 3: pending |
| `tree/node_tests.blood` | 14 | T2 | `src/tests/tree_node.rs` | 14 |  |
| `tree_search_tests.blood` | 12 | T2 | `src/tests/tree_search.rs` | 11 | 1: pending |
| `tree_tests.blood` | 24 | T2 | `src/tests/tree.rs` | 24 |  |
| `trigger_tests.blood` | 41 | T7 | `src/tests/trigger.rs` | 40 | 1: pending |
| `trusted_writer_tests.blood` | 10 | T7 | `src/tests/trusted_writer.rs` | 10 |  |
| `vacuum_tests.blood` | 8 | T5 | `src/tests/vacuum.rs` | 5 | 3: pending |
| `wal_commit_tests.blood` | 7 | T1 | `src/tests/wal_commit.rs` | 3 | 4: pending |
| `wal_concurrency_tests.blood` | 43 | T1 | `src/tests/wal_concurrency.rs` | 34 | 9: pending |
| `wal_durability_tests.blood` | 8 | T1 | `src/tests/wal_durability.rs` | 6 | 2: pending |
| `wal_index_tests.blood` | 9 | T1 | `src/tests/wal_index.rs` | 9 |  |
| `wal_restart_tests.blood` | 13 | T1 | `src/tests/wal_restart.rs` | 10 | 3: pending |
| `wal_shm_rw_tests.blood` | 25 | T1 | `src/tests/wal_shm_rw.rs` | 22 | 3: pending |
| `window_tests.blood` | 3 | T3 | `src/tests/window.rs` | 3 |  |
| `write/fast_dml_tests.blood` | 87 | T7 | `src/tests/write_fast_dml.rs` | 70 | 17: pending |
| `write/mutation_tests.blood` | 61 | T7 | `src/tests/write_mutation.rs` | 60 | 1: pending |
| `write/upsert_tests.blood` | 14 | T7 | `src/tests/write_upsert.rs` | 13 | 1: pending |
| `write/view_tests.blood` | 5 | T7 | `src/tests/write_view.rs` | 5 |  |
| **total** | **1683** | | | **1395** | 39 out of scope |
<!-- tests:end -->

### Tests not ported yet

<!-- pending:begin -->
| Test | Blocked by |
|---|---|
| `b10e::b10e_ffi_ext_reports_pragma_trusted_schema_getter_and_setter_as_readonly_and_handles_readonly_opens` | C interface: BSQLITE_OPEN_CREATE |
| `bulk_b8::b8_vacuum_main_keeps_exact_rows_across_one_page_medium_and_multi_run_tables_in_delete_and_wal` | uses b8_vacuum_parity: uses b8_num: no runtime support for rt::text::parse_u64 |
| `bulk_b8::b8_vacuum_main_at_512_4096_and_65536_byte_pages_empties_a_real_freelist` | uses b8_num: no runtime support for rt::text::parse_u64 |
| `bulk_b8::b8_vacuum_main_failing_at_any_write_or_sync_of_a_multi_run_batch_leaves_the_old_rows_after_a_crash` | std fn: std.sim.Disk.faults |
| `bulk_b8::b8b_truncated_spool_fails_cleanly_and_simdisk_eio_at_protects_spilled_create_index` | std fn: std.sim.Disk.faults |
| `concurrent_stmt::concurrent_abi_resident_fastselect_fastpoint_isolation_and_close_handle_busy_gate` | C interface: ChildCall |
| `concurrent_stmt::concurrent_abi_prepare_next_returns_abi_busy_5_on_active_busy_refusals` | C interface: ChildCall |
| `concurrent_stmt::concurrent_per_statement_sql_clock_survives_interleaved_reads_writes_and_real_clock_siblings` | C interface: ChildCall |
| `connection::connection_cannot_keep_writing_after_publisher_failure` | std fn: std.sim.Disk.faults |
| `disk_full::disk_full_on_exact_1733_repro_reports_error_full` | std fn: std.sim.Disk.faults |
| `disk_full::rollback_journal_disk_full_mid_commit_returns_error_full_and_leaves_db_intact` | std fn: std.sim.Disk.faults |
| `disk_full::wal_disk_full_mid_commit_and_during_checkpoint_returns_error_full_and_leaves_db_intact` | std fn: std.sim.Disk.faults |
| `disk_full::vacuum_hitting_disk_full_in_delete_and_wal_modes_returns_error_full_and_preserves_db` | std fn: std.sim.Disk.faults |
| `disk_full::wal_creation_recovers_after_a_full_disk_during_main_probe_or_directory_sync` | variant guess: .SyncWal for None of ['FaultOp'] |
| `disk_full::fault_injected_fs_maps_edquot_and_enospc_across_ops_to_full_while_preserving_io` | std fn: FaultCtrl.arm |
| `disk_full::reader_open_falls_back_to_read_only_when_readwrite_open_hits_enospc` | std fn: FaultCtrl.arm |
| `disk_full::workspace_scratch_preserves_full_on_enospc_and_maps_scratch_eof_to_io` | std fn: FaultCtrl.arm |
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
| `dst_cut::dst_1_wal_commit_survives_sim_fs_cut_sweep_across_every_cut_edge` | layer: std.sim.SimDisk , std.sys.SimFs , DstWalCommitTarget |
| `dst_cut::dst_1_wal_truncate_checkpoint_survives_sim_fs_cut_sweep_across_every_cut_edge` | layer: std.sim.SimDisk , std.sys.SimFs , DstWalCheckpointTarget |
| `dst_cut::dst_1_rollback_journal_commit_survives_sim_fs_cut_sweep_across_every_cut_edge` | layer: std.sim.SimDisk , std.sys.SimFs , DstRollbackTarget |
| `dst_regress::dst_regress_1_reopened_unsynced_0_byte_wal_syncs_parent_before_acknowledging_full_commit` | layer: std.sys.SimFs |
| `dst_regress::dst_regress_1b_retrying_adopt_after_sync_parent_eio_on_same_handle_still_drains_parent` | layer: std.sys.SimFs |
| `dst_regress::dst_regress_1c_begin_generation_resets_handoff_on_sync_parent_eio_and_drains_on_retry` | layer: std.sys.SimFs |
| `dst_regress::dst_regress_2_guard_recover_treats_torn_zeroed_and_multi_page_zeroed_wal_as_empty` | layer: std.sys.SimFs |
| `dst_regress::dst_regress_3_short_write_on_fd_backed_shm_areadmark_restores_unused_mark_and_does_not_wedge_writer` | std fn: std.sim.Disk.faults |
| `dst_regress::dst_regress_3c_guard_take_slot_restores_prev_mark_when_upgrading_a_kept_slot_fails_short_write` | std fn: std.sim.Disk.faults |
| `dst_regress::dst_regress_3b_guard_write_exact_and_guard_append_fd_cover_partial_zero_overflow_and_eintr_limit` | std fn: DrIoCtrl.set |
| `dst_regress::dst_regress_4_sample_published_retries_eintr_propagates_eio_and_returns_none_on_torn_header` | std fn: std.sim.Disk.faults |
| `dst_regress::dst_regress_4b_refresh_writer_locked_in_propagates_eio_and_returns_busy_on_torn_header` | std fn: std.sim.Disk.faults |
| `dst_regress::dst_regress_trace_faults_preserves_optional_simfsfaults_fields_and_rebases_counters` | std fn: std.sim.Disk.faults |
| `dst_regress::dst_regress_5_peer_adopted_wal_drains_before_write_and_reverts_handoff_on_sync_parent_eio` | layer: std.sys.SimFs |
| `dst_regress::dst_regress_7_changed_token_refresh_refuses_linked_mutable_wals_and_rejects_cross_database_swaps_without_poisoning` | std fn: SwapCtrl.arm |
| `dst_regress::dst_regress_8_exclusive_wal_creation_rejects_directory_swap_and_swap_and_restore_without_writing_or_installing_wal` | std fn: SwapCtrl.arm |
| `dst_regress::dst_regress_9_parent_dir_sync_rejects_directory_swap_including_hard_linked_wal_and_drains_on_retry` | std fn: SwapCtrl.watch_dir |
| `durability_audit::durability_audit_p1_1_dangling_symlink_and_racing_empty_journal_are_refused_by_o_excl` | no runtime support for rt::sys::Fs::lstat |
| `durability_audit::durability_audit_p1_4_a_retire_that_fails_after_unlinking_the_log_poisons_the_pager` | std fn: DaFaultCtrl.arm |
| `durability_audit::durability_audit_p2_3_ws_unlinked_leaves_no_orphan_scratch_name_when_verification_fails` | std fn: DaFaultCtrl.arm |
| `ergonomics::database_transaction_commits_on_normal_return_and_rolls_back_on_failure` | translation does not compile: E0308 mismatched types |
| `ergonomics::database_transaction_handles_closure_local_early_return_nesting_and_manual_end` | translation does not compile: E0308 mismatched types |
| `ergonomics::database_transaction_rolls_back_on_deferred_fk_commit_failure_and_preserves_primary_error_when_rollback_fails` | std fn: std.sim.Disk.faults |
| `ergonomics::database_satisfies_std_portable_and_open_memory_rw_creates_a_writable_private_db` | uses assert_database_portable: compile: E0405 cannot find trait `Portable` in this scope |
| `ergonomics::database_open_rw_creates_missing_parent_directories_handles_invalid_paths_and_spills_past_64_kib` | no runtime support for rt::sys::Fs::create_dir |
| `ergonomics::database_transaction_immediate_acquires_write_lock_upfront_commits_and_rolls_back_on_error` | translation does not compile: E0308 mismatched types |
| `exclusive_wal::exclusive_wal_failed_sync_after_empty_truncate_poisons_pager` | layer: W8xSyncFailFs |
| `exclusive_wal::exclusive_wal_try_step_fast_dml_returns_done_when_wal_is_pinned_and_skip_when_wal_is_absent` | C interface: ChildCall |
| `fast_dml_slab::plan_defrag_image_and_slab_check_swap_known_match_fd_image_byte_for_byte` | unbound: verify |
| `fast_dml_slab::slab_check_remove_counted_maintains_exact_free_bytes_and_matches_uncached_across_coalescing` | unbound: verify |
| `fast_dml_slab::leafcache_and_single_set_update_delete_match_fast_paths_0_across_savepoints_rollbacks_eviction_and_edge_types` | unbound: verify |
| `fast_dml_slab::total_0_cells_fail_corrupt_in_nb_take_run_tr_rowid_hit_tr_rowid_lookup_and_fd_walk_arith1` | translation does not compile: E0502 cannot borrow `db.session` as mutable because it is also borrowed as immutable |
| `fast_dml_slab::slab_check_remove_known_matches_uncached_and_keeps_every_16_lane_hint_on_a_live_freeblock` | translation does not compile: E0308 `if` and `else` have incompatible types |
| `fast_dml_slab::fast_delete_inline_class_count_decrement_matches_slow_path_across_widths_nulls_and_fallbacks` | uses w8_evidence_eq: compile: E0507 cannot move out of `a.current` which is behind a shared reference |
| `fast_insert::fast_insert_keeps_the_original_error_and_resets_changes_when_a_spill_poisons_the_pager` | std fn: std.sim.Disk.faults |
| `fast_insert::fast_insert_reports_a_transient_read_error_in_its_descent_and_leaves_the_transaction_live` | std fn: std.sim.Disk.faults |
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
| `h08_high::h08_c001_fast_upsert_rejects_explicit_rowid_alias_column_target_and_preserves_pk_semantics` | translation does not compile: E0502 cannot borrow `db.session` as mutable because it is also borrowed as immutable |
| `h08_high::h08_c002_free_chain_rejects_short_boundary_and_trunk_crossing_cycles_without_mutating_freelist` | translation does not compile: E0433 cannot find type `Map` in this scope |
| `index_scan_perf::count_predicates_affinity_collation_clauses_partial_index_and_stale_dangling_index_safety` | uses rs_scope: C interface: claim_db |
| `index_scan_perf::trimmed_without_rowid_secondary_scan_charges_trimseen_from_vec_cap_and_re_verifies_in_two_passes` | no runtime support for rt::perf::steps |
| `memory::a_private_volume_writes_spills_unwinds_indexes_vacuums_and_exports_with_no_file_service_call` | std fn: MmCalls.total |
| `memory::an_abi_private_volume_steps_resets_finishes_exports_and_reopens_with_no_mount_or_file_service_call` | std fn: MmCalls.total |
| `node_edit::node_edit_an_equal_size_replacement_of_an_overflowing_cell_is_planned_as_drop_and_insert` | translation does not compile: E0502 cannot borrow `same` as immutable because it is also borrowed as mutable |
| `ops_b7::intlookup_intset_and_scope_plumb_and_hash_with_distinct_sipkeys` | no runtime support for rt::hash::mix64 |
| `pager_memo::pager_concurrent_parked_reader_wal_commit_vacuum_shrink_and_fast_paths_1_0_parity` | translation does not compile: E0282 type annotations needed |
| `pager_pool::pager_coordinates_reject_invalid_geometry_the_lock_gap_protocol_sentinels_and_wrapping_epochs` | std fn: std.arena.Ordinal.index |
| `pager_pool::delete_prepared_inserts_reuse_the_exclusive_lock_but_verify_names_before_commit` | std fn: PlFsCtrl.stats |
| `pager_pool::delete_mode_wal_to_delete_releases_lock_hot_journal_reloads_and_pinned_refill_avoids_stat` | std fn: PlFsCtrl.stats |
| `pager_pool::delete_mode_failed_admission_clears_facts_and_recovers_proof_on_next_call` | std fn: PlFsCtrl.reset_fault |
| `pager_pool::shm_aliasing_wal_or_journal_during_rollback_to_wal_retry_fails_without_truncating_log` | std fn: PlFsCtrl.reset_fault |
| `pager_pool::live_writer_join_rejects_a_wal_or_journal_linked_during_rollback_refresh_retry` | std fn: PlFsCtrl.reset_fault |
| `pager_pool::truncating_a_512_byte_database_to_zero_while_idle_resets_virtual_pool_geometry` | translation does not compile: E0515 cannot return value referencing local variable `tr` |
| `pager_pool::missing_shm_contention_retries_without_poisoning_and_closes_new_descriptor` | std fn: PlFsCtrl.reset_fault |
| `pager_pool::main_lock_partial_acquisition_unlock_failure_reports_lost_and_poisons_pager` | std fn: PlFsCtrl.reset_fault |
| `pager_pool::autocommit_reindex_reloads_catalog_before_releasing_lock` | std fn: PlFsCtrl.reset_fault |
| `pager_pool::failed_wal_downgrade_releases_exclusive_main_lock_and_poisoned_idle_locked_wal_drops_guard` | std fn: PlFsCtrl.reset_fault |
| `pager_pool::reader_unable_to_create_shm_keeps_racing_attachment_and_alone_check_inside_retry_loop` | std fn: PlFsCtrl.reset_fault |
| `pager_pool::failed_wal_switch_with_pre_existing_orphan_empty_shm_releases_idle_locked_guard` | std fn: PlFsCtrl.reset_fault |
| `point_scratch::a_warm_rowid_seek_allocates_only_the_owned_projection_and_column_metadata` | no runtime support for rt::perf::heap_allocs |
| `poison::poison_at_execution_or_early_completion_spends_the_family_but_still_permits_cleanup` | variant guess: .Exec for None of ['ParentCall', 'FailureSite'] |
| `prepared_write::prepared_values_binds_once_across_tuples_expressions_and_returning` | translation does not compile: E0689 can't call method `to_bits` on ambiguous numeric type `{float}` |
| `prepared_write::prepared_spilled_returning_completes_257_updates_once_on_done_reset_and_finish` | variant guess: .Reset for None of ['ChildCall', 'FailureSite', 'DrainExit'] |
| `prepared_write::prepared_finalize_reports_a_late_publish_error_leaves_the_connection_close_only` | std fn: std.sim.Disk.faults |
| `real_edge::try_pop_range_buf_and_bas_finish_gate_enforce_drain_buf_is_int2_c124` | no runtime support for rt::hot::try_box_ticket |
| `resident::a_private_volume_steps_warm_point_reads_without_mounting_and_falls_back_exactly` | C interface: ChildCall |
| `resident::a_private_volume_falls_back_on_overflow_rows_and_cold_pages_and_still_answers_exactly` | C interface: ChildCall |
| `resident::a_refused_resident_overflow_seek_keeps_the_leaf_memo_so_the_mounted_retry_pays_the_full_descent` | C interface: ChildCall |
| `resident::an_image_volume_reader_steps_resident_and_a_statement_never_steps_on_another_connection` | C interface: ChildCall |
| `resident::unseekable_bound_rowids_answer_done_resident_with_no_file` | variant guess: .Real for None of ['Dflt', 'HoleKind', 'Affinity', 'Val'] |
| `resident::a_private_volume_steps_two_to_eight_column_point_projections_resident_and_resets_and_finishes_them_unmounted` | variant guess: .Int for None of ['Dflt', 'HoleKind', 'Val', 'OwnedVal'] |
| `resident::a_refused_point_projection_leaves_its_seek_untraced_and_a_cold_pool_splits_answers_between_resident_and_mounted` | C interface: ChildCall |
| `rollback::delete_leaf_each_i_o_failure_suppresses_returning_and_restart_sees_a_valid_commit_boundary` | std fn: std.sim.Disk.faults |
| `session::outcome_ran_reports_whether_a_statement_executed_on_database_exec_and_script_helpers` | layer: std.sys.MemFs , std.sys.Stdio.Capture , std.sys.Clock.Fixed |
| `spill::a_completed_spill_fails_before_a_later_expression_or_statement` | std fn: std.sim.Disk.faults |
| `spill::stdio_playback_matches_descriptor_playback_across_repeats_a_direct_write_and_the_tail` | layer: std.sys.MemFs , std.sys.Stdio.Capture |
| `spill::execute_script_stdio_writes_small_answers_from_memory_and_spills_only_past_flush_at` | layer: std.sys.MemFs , std.sys.Stdio.Capture , std.sys.Clock.Fixed |
| `spill::a_number_ending_within_flush_at_stays_in_memory_and_an_answer_past_it_needs_scratch` | layer: std.sys.MemFs , std.sys.Stdio.Capture , std.sys.Clock.Fixed |
| `spill::a_spill_failure_during_sparse_delete_returning_aborts_before_commit_with_no_later_mutation_or_output` | std fn: std.sim.Disk.faults |
| `spill::a_65536_byte_select_followed_by_an_empty_output_insert_never_opens_scratch` | layer: std.sys.MemFs , std.sys.Stdio.Capture , std.sys.Clock.Fixed |
| `spill::spill_open_leaves_no_orphan_scratch_file_when_verify_locked_path_fails` | std fn: DaFaultCtrl.arm |
| `sql_dropin::dropin_scalar_probes_match_sqlite_output` | uses check_dropin: no runtime support for rt::text::show |
| `sql_dropin::unhex_matches_sqlite_3_55_0_skip_characters_and_nul_handling` | uses check_dropin: no runtime support for rt::text::show |
| `sql_dropin::dropin_date_and_time_queries_match_sqlite_output` | uses check_dropin: no runtime support for rt::text::show |
| `sql_dropin::dropin_json1_queries_match_sqlite_output` | uses check_dropin: no runtime support for rt::text::show |
| `sql_dropin::dropin_json5_queries_match_sqlite_output` | uses check_dropin: no runtime support for rt::text::show |
| `sql_dropin::dropin_core_and_trigger_scripts_match_sqlite_output` | uses check_dropin: no runtime support for rt::text::show |
| `sql_dropin::dropin_changes_ffi_getters` | C interface: c_bs_changes |
| `sql_dropin::dropin_extra_scripts_match_sqlite_output` | uses check_dropin: no runtime support for rt::text::show |
| `sql_dropin::dropin_audit_a6_ffi_counter_getters_gate_busy_and_poison` | C interface: c_bs_changes |
| `stable_frames::full_checkpoint_reused_wal_and_a_later_normal_commit_survive_a_crash_after_checkpoint` | layer: std.sys.SimFs |
| `stable_frames::reopening_a_wal_with_a_normal_commit_requires_durable_replay_before_copying_main` | layer: std.sys.SimFs |
| `tcl_parity::tcl_parity_leading_colon_named_parameters_explain_with_params_and_parenthesized_glob` | C interface: BSQLITE_OPEN_CREATE |
| `transaction::create_database_guard_database_concurrent_creation_replacement_preexisting_sidecars_and_open_existing_empty_preserve_com` | layer: std.sys.MemFs , CreateRaceMem |
| `transaction::create_database_systemfs_dev_inode_revalidation_preexisting_sidecars_interrupted_0_byte_init_and_multi_process_concurren` | std fn: std.sys.Fs.remove_tree |
| `transaction::mutable_sidecars_reject_unrelated_hard_links_at_open_lazy_adoption_and_rollback_refresh` | std fn: PlFsCtrl.reset_fault |
| `transaction::mutable_sidecars_require_available_link_counts_on_named_and_pinned_files_including_creation` | std fn: MissingIdCtrl.configure |
| `transaction::nb1_missing_inode_0_identity_fails_closed_across_create_open_replacement_and_sidecars_while_preserving_memfs_simfs_dev_0` | layer: std.sys.MemFs , MissingIdMem |
| `transaction::file_identity_requires_a_known_complete_number_on_the_same_volume_independent_of_size` | translation does not compile: E0422 cannot find struct, variant or union type `Timestamp` in this scope |
| `transaction::high_only_file_numbers_survive_reopen_and_an_upper_word_swap_refuses_the_locked_name` | std fn: MissingIdCtrl.configure |
| `transaction::transaction_savepoint_rollback_preserves_write_txn_state_across_memory_delete_and_wal` | uses check_savepoint_txn_state: C interface: BSQLITE_OPEN_CREATE |
| `tree_search::zero_copy_comparator_parity_across_all_serial_types_and_int_vs_real_edges` | translation does not compile: E0689 can't call method `to_bits` on ambiguous numeric type `{float}` |
| `trigger::trigger_direct_insert_falls_back_on_absent_and_watch_lease_guards` | layer: TrigLeaseFs |
| `vacuum::vacuum_deferred_shrink_skips_untouched_tail_in_journal_keeps_sync_order_and_recovers_trailing_bytes` | layer: std.sys.SimFs |
| `vacuum::vacuum_simfs_eio_at_crash_at_every_write_sync_unlink_truncate_leaves_old_or_new_rows_intact` | std fn: std.sim.Disk.faults |
| `vacuum::vacuum_normal_shrink_retains_tail_preimages_when_crash_keeps_journal_entry_and_truncated_main` | std fn: std.sim.Disk.crash_from |
| `wal_commit::fresh_wal_under_normal_drains_header_before_parent_dir_and_before_frames` | layer: std.sys.SimFs |
| `wal_commit::simfs_eio_during_fresh_normal_wal_generation_resets_handoff_and_drains_parent_on_retry` | std fn: std.sim.Disk.faults |
| `wal_commit::sample_published_mapped_and_validate_shm_frontier_propagate_eio_and_reject_torn_headers` | std fn: std.sim.Disk.faults |
| `wal_commit::publish_index_frames_after_rejects_stale_prev_hint_mxframe_and_ichange` | uses wr_has_rw: compile: E0507 cannot move out of `p.io.shm_rw` as enum variant `Some` which is behind a shared reference |
| `wal_concurrency::wal_concurrency_simultaneous_wal_creation_preserves_the_winning_commit` | layer: Fs.CreateOnWalUnlink ( peer , busy ) |
| `wal_concurrency::wal_concurrency_a_sidecar_appearing_after_the_probe_blocks_page_one_publication` | layer: Fs.SidecarOnWalUnlink ( sidecar ) |
| `wal_concurrency::wal_concurrency_busy_timeout_retries_a_live_wal_write_lock_and_times_out_cleanly` | uses wc_contend_elapsed: unbound: scope |
| `wal_concurrency::wal_concurrency_read_only_shm_fails_closed_instead_of_joining_unserialized` | no runtime support for rt::sys::set_file_mode |
| `wal_concurrency::wal_concurrency_prepared_dml_behind_concurrent_ddl_rebinds_to_the_refreshed_catalog` | uses wc_prepared_ddl_check: unbound: scope |
| `wal_concurrency::wal_concurrency_poisoned_pager_releases_the_wal_write_lock` | std fn: std.sim.Disk.faults |
| `wal_concurrency::wal_concurrency_contended_truncated_shm_refuses_busy_without_clobbering_and_read_only_truncated_shm_fails_closed` | no runtime support for rt::sys::set_file_mode |
| `wal_concurrency::wal_concurrency_shm_helpers_reject_region_0_past_shm_first_underflow_frames_and_huge_regions` | std fn: std.sys.Env.var |
| `wal_concurrency::wal_concurrency_unpinned_scan_wal_treats_header_truncated_as_empty_log_and_spilled_shrink_prunes_bounded` | layer: WcShortWalHeaderFs |
| `wal_durability::an_empty_checkpoint_reports_no_success_when_an_inherited_flush_fails` | std fn: std.sim.Disk.faults |
| `wal_durability::a_failed_wal_drain_probe_leaves_delete_mode_and_any_existing_sidecar_intact` | std fn: std.sim.Disk.faults |
| `wal_restart::wal_restart_an_adopted_writer_drains_a_foreign_backfill_before_retiring_the_log` | layer: std.sim.SimDisk , std.sys.SimFs |
| `wal_restart::wal_restart_power_loss_after_a_full_commit_preserves_main_and_the_new_generation` | std fn: std.sim.Disk.crash |
| `wal_restart::wal_close_failed_checkpoint_on_disk_full_leaves_wal_and_committed_rows_intact` | std fn: std.sim.Disk.faults |
| `wal_shm_rw::wal_shm_map_commits_publish_through_the_writable_map_keep_a_writer_locked_pin_and_agree_with_the_descriptor_header` | uses wr_has_rw: compile: E0507 cannot move out of `p.io.shm_rw` as enum variant `Some` which is behind a shared reference |
| `wal_shm_rw::wal_shm_map_another_package_can_read_a_borrowed_map_but_cannot_project_either_database_field` | std fn: std.sys.Env.var |
| `wal_shm_rw::wal_shm_map_commits_past_region_zero_a_truncating_checkpoint_and_a_mode_round_trip_keep_every_reader_exact` | translation does not compile: E0507 cannot move out of `w.session.pager.io.shm_rw` which is behind a mutable reference |
| `write_fast_dml::in_place_remove_swap_and_fragmented_insert_match_the_full_image_planner` | unbound: verify |
| `write_fast_dml::a_mixed_30k_row_workload_agrees_with_ordinary_dml_in_rollback_and_wal_modes` | unbound: verify |
| `write_fast_dml::fast_update_and_delete_keep_the_spill_error_poison_the_pager_and_report_no_changes` | layer: std.sys.SimFs |
| `write_fast_dml::public_step_mixed_dml_on_indexed_and_plain_tables_matches_ordinary_dml_and_a_model` | unbound: verify |
| `write_fast_dml::a_write_fault_inside_a_fast_split_poisons_the_pager_and_reports_no_changes` | layer: std.sys.SimFs |
| `write_fast_dml::autocommit_exec_bulk_update_matches_ordinary_dml_and_respects_cached_operand_holes` | translation does not compile: E0502 cannot borrow `a.session` as mutable because it is also borrowed as immutable |
| `write_fast_dml::fa_put_int_buf_and_mu_account_ints_guards_and_fast_append_ints_sql_parity` | C interface: ChildCall |
| `write_fast_dml::cached_join_cached_alt_fk_5_between_point_and_empty_range_exit` | C interface: ChildCall |
| `write_fast_dml::drain_stored_cursor_at_overflow_guards_and_reenter_reader_child_stale_catalog_check` | C interface: BAS_FLAG_EAGER_DONE |
| `write_fast_dml::point_pack_payload_direct_positive_and_negative_direct_call_checks` | C interface: point_pack_payload_direct |
| `write_fast_dml::point_pack_payload_direct_handles_2_byte_serial_types_and_rejects_overlong_or_3_byte` | C interface: point_pack_payload_direct |
| `write_fast_dml::verify_seek_page_slow_branch_non_contiguous_and_freeblock_parity_plus_eviction_point_pack` | C interface: finish_single_resident |
| `write_fast_dml::write_binding_bytes_slot_savepoint_cow_on_private_known_slot_and_rollback_batch_point` | C interface: BAS_FLAG_RESET_FIRST |
| `write_fast_dml::reader_rollback_batch_reload_ddl_wal_transition_and_busy_latch` | C interface: BAS_FLAG_RESET_FIRST |
| `write_fast_dml::zero_byte_virtual_reload_on_warmed_writer_and_wal_refresh_error_lock_cleanup` | std fn: std.sim.Disk.faults |
| `write_fast_dml::open_memory_inline_12_byte_page_1_header_patch_matches_encode_head_guards_rollback_and_bypasses_non_counter_edits` | uses fdt_export: C interface: export_volume |
| `write_fast_dml::open_memory_lazy_memory_dirty_flushes_on_resize_pool_fork_frame_steal_read_run_export_volume_vacuum_and_preserves_rollba` | uses fdt_export: C interface: export_volume |
| `write_mutation::multi_table_dml_keeps_single_row_writes_in_delta_and_matches_full_admitted_histograms` | translation does not compile: E0507 cannot move out of `a.state` which is behind a shared reference |
| `write_upsert::upsert_rowid_fast_path_covers_literals_params_affinity_overflow_null_nan_0_0_text_and_blob` | translation does not compile: E0689 can't call method `to_bits` on ambiguous numeric type `{float}` |
| `tree_bulk::bulk_builder_streams_a_table_tree_through_allocate_and_emit_into_a_fixed_root_that_proves` | uses bk_open: compile: E0502 cannot borrow `*image` as immutable because it is also borrowed as mutable |
| `tree_bulk::bulk_builder_promotes_real_index_keys_and_forms_the_fixed_root_last_even_at_page_1` | uses bk_open: compile: E0502 cannot borrow `*image` as immutable because it is also borrowed as mutable |
| `tree_bulk::bulk_vacuum_main_honors_pragma_synchronous_and_keeps_unreserved_pages_header_and_index_intact` | layer: std.sys.SimFs |
| `storage_snapshot_guard::guard_a_word_past_a_live_map_s_end_falls_back_to_the_descriptor_instead_of_reading_zero` | no runtime support for rt::SharedReadMap::from_bytes |
| `storage_snapshot_guard::guard_abandon_slot_surfaces_downgrade_and_unlock_failures_without_retrying` | std fn: SgLockCtrl.set |
| `storage_snapshot_guard::guard_repin_poisons_pager_only_when_abandoning_a_slot_lock_fails` | std fn: SgLockCtrl.set |
| `storage_snapshot_guard::guard_post_commit_repin_keeps_poisoned_state_on_lost_slot_unlock` | std fn: SgLockCtrl.set |
| `storage_snapshot_guard::guard_reset_index_for_generation_poisons_pager_and_clears_wal_token_on_mid_reset_write_failure` | std fn: std.sim.Disk.faults |
| `storage_snapshot_guard::guard_create_shm_distinguishes_created_from_adopted_inodes` | std fn: SgShmRaceControl.snapshot |
| `storage_snapshot_guard::guard_never_unlinks_a_newly_created_shm_adopted_by_a_racing_peer` | std fn: SgShmRaceControl.arm |
| `storage_snapshot_guard::claim_wal_index_removes_a_failed_fresh_shm_only_while_holding_exclusive_locks` | std fn: SgShmRaceControl.arm |
| `storage_undo_journal::undo_journal_header_parses_an_armed_stock_segment_and_treats_recognized_unarmed_prefixes_as_inert` | translation does not compile: E0502 cannot borrow `rec` as immutable because it is also borrowed as mutable |
| `storage_undo_journal::undo_delete_publication_follows_the_verified_journal_arm_main_unlink_and_directory_order` | layer: std.sys.SimFs |
| `storage_undo_journal::undo_p09_a_fault_at_every_durable_step_leaves_old_or_new_after_power_loss_never_a_mixture` | std fn: std.sim.Disk.faults |
| `storage_undo_journal::undo_hot_replay_restores_damaged_main_byte_for_byte_survives_a_second_crash_and_then_retires` | std fn: std.sim.Disk.faults |
| `storage_undo_journal::undo_p0_3_a_commit_over_an_unrestored_hot_journal_restores_main_first_and_publishes` | layer: std.sys.SimFs |
| `storage_undo_journal::undo_r2_p0_1_a_torn_genesis_main_beside_its_armed_journal_is_truncated_before_the_journal_goes` | std fn: std.sim.Disk.crash |
| `storage_undo_journal::undo_r2_p0_1_a_crashed_genesis_commit_is_never_resurrected_by_a_later_failed_commit` | std fn: std.sim.Disk.crash |
| `storage_undo_journal::undo_delete_honors_synchronous_full_extra_5_syncs_normal_3_syncs_and_off_0_syncs` | variant guess: .Extra for None of ['SyncPolicy', 'OuterSlot'] |
| `storage_undo_journal::undo_1_mib_publication_run_coalesces_multi_sector_writes_preserves_extra_verification_and_shrink_tail` | layer: std.sys.SimFs |
| `storage_versions::trace_disk_logs_durable_effects_by_opened_path_and_counts_faults_from_the_request` | std fn: std.sim.Disk.faults |
| `storage_wal_write::wal_write_first_adoption_drains_main_the_wal_prefix_and_the_parent_once_before_the_first_frame` | layer: std.sys.SimFs |
| `storage_wal_write::wal_write_warm_commits_drain_the_wal_once_under_full_extra_and_default_and_never_under_explicit_normal` | layer: std.sys.SimFs |
| `storage_wal_write::wal_write_truncate_checkpoint_installs_the_newest_committed_pages_drains_main_then_empties_the_wal` | layer: std.sys.SimFs |
| `storage_wal_write::wal_write_complete_exclusive_checkpoints_preserve_the_wal_until_the_next_append` | layer: TraceDisk , std.sys.SimFs |
| `storage_wal_write::wal_write_p10_a_checkpoint_with_no_committed_frame_reports_zeros_twice_and_never_creates_a_wal` | layer: std.sys.SimFs |
| `storage_wal_write::wal_write_p10_an_acknowledged_full_commit_survives_every_simulated_power_loss` | std fn: std.sim.Disk.crash |
| `storage_wal_write::wal_write_integration_delete_to_wal_and_back_sets_both_version_bytes_and_leaves_no_data_wal` | layer: std.sys.SimFs |
| `storage_wal_write::wal_write_the_first_commit_of_a_fresh_generation_is_drained_under_full_and_survives_every_power_loss` | std fn: std.sim.Disk.crash |
| `storage_wal_write::wal_write_a_checkpoint_after_normal_commits_drains_the_log_before_the_first_main_write` | std fn: std.sim.Disk.crash |
| `storage_wal_write::wal_write_p0_1_an_inherited_zero_wal_is_drained_before_rollback_publication_and_stays_empty` | std fn: std.sim.Disk.crash |
| `storage_wal_write::wal_write_a_missing_name_needs_one_parent_drain_an_empty_log_no_main_drain_and_a_new_inode_no_prior_header_to_retire` | layer: std.sys.SimFs |
| `storage_wal_write::wal_write_fresh_generation_under_normal_still_drains_the_header_and_fullfsync_off_leaves_checkpoint_to_drain_stably` | layer: std.sys.SimFs |
| `storage_wal_write::wal_write_keeps_stable_unknown_on_restart_reset_non_empty_adopt_and_write_generation_failure_after_cut_or_write` | layer: std.sys.SimFs |
| `storage_wal_write::write_generation_fails_resourcelimit_on_an_exhausted_clock_before_touching_wal` | layer: std.sys.SimFs |
| `storage_wal_write::write_generation_installs_the_new_generation_and_poisons_when_the_old_map_drop_fails` | variant guess: .Defer for None of ['HeaderDrain', 'TailWhere', 'SubNeed', 'SlotEval'] |
| `storage_work::workspace_spool_is_unlinked_independent_and_reused_until_teardown` | translation does not compile: E0425 cannot find function `list` in module `fs` |
| `schema_default::parse_stored_call_accepts_order_by_in_stored_defaults_views_and_triggers_while_keeping_validation` | translation does not compile: E0596 cannot borrow `bad_t.cols` as mutable, as it is behind a `&` reference |
| `schema_default::parse_stored_call_parse_call_and_parse_aggregate_enforce_call_arg_and_order_by_ceilings` | translation does not compile: E0596 cannot borrow `char_t.cols` as mutable, as it is behind a `&` reference |
| `fts5_fts5::seeded_fts5_varint_boundaries_and_poslist_decoding_match_reference` | unbound: seed |
| `fts5_fts5::seeded_fts5_tombstone_page_insert_lookup_and_load_limit_match_reference` | unbound: seed |
| `fts5_fts5::seeded_fts5_unicode61_tokenizer_and_diacritic_modes_match_reference` | unbound: seed |
| `fts5_fts5::seeded_fts5_porter_stemmer_preserves_prefix_bounds_and_measure_invariants` | unbound: seed |
| `fts5_fts5::seeded_fts5_match_query_parser_matches_reference_grammar` | unbound: seed |
| `fts5_fts5::seeded_fts5_external_content_dml_match_and_savepoints_match_oracle` | unbound: seed |
| `fts5_fts5::seeded_fts5_contentless_delete_tombstones_and_savepoints_match_oracle` | unbound: seed |
| `functions_datetime::dt_civil_helpers_round_trip_a_400_year_cycle_and_i64_extremes` | no runtime support for rt::time::CIVIL_MIN_DAY |
| `functions_json1_tvf::json_each_json_tree_outer_scope_tracking_and_scalar_subquery_edge_cases` | uses jtvf_one: compile: E0507 cannot move out of index of `Vec<String>` |
| `functions_json1_tvf::json_each_json_tree_exists_projection_stripping_and_correlated_cte_caching` | uses jtvf_one: compile: E0507 cannot move out of index of `Vec<String>` |
| `functions_json1_tvf::json_each_json_tree_trailing_join_guards_alias_resolution_and_truth_keywords` | uses jtvf_one: compile: E0507 cannot move out of index of `Vec<String>` |
| `functions_json1_tvf::json_each_json_tree_nested_alias_depth_and_boolean_short_circuit_scheduling` | uses jtvf_one: compile: E0507 cannot move out of index of `Vec<String>` |
| `functions_json1_tvf::json_each_json_tree_diamond_cte_isolation_rowid_shadowing_and_coalesce_folding` | uses jtvf_one: compile: E0507 cannot move out of index of `Vec<String>` |
| `functions_json1_tvf::json_each_json_tree_syntactic_zero_folding_absorbed_constants_and_order_by_purity` | uses jtvf_one: compile: E0507 cannot move out of index of `Vec<String>` |
| `functions_json1_tvf::json_each_json_tree_deep_row_comparisons_collate_provenance_and_cte_restoration` | uses jtvf_one: compile: E0507 cannot move out of index of `Vec<String>` |
| `functions_json1_tvf::json_each_json_tree_correlated_budgets_outer_refs_skip_proj_rowscalar_and_pre_guards` | uses jtvf_one: compile: E0507 cannot move out of index of `Vec<String>` |
| `query_fast_scan::without_rowid_fastpoint_matches_full_scan_across_asc_desc_interior_pages_coercion_and_collations` | C interface: close_handle |
| `query_fast_scan::pull_next_clocked_caches_cloned_query_across_rows_refreshes_on_clock_change_and_clears_on_reset` | no runtime support for rt::perf::heap_allocs |
| `query_group_scan::groupindex_keys_hashes_with_sipkey_across_distinct_keys_and_rehashes` | no runtime support for rt::hash::wyhash |
| `query_topk::mixed_storage_classes_and_exact_2_53_2_63_int_real_ordering_preserve_tags` | translation does not compile: E0308 mismatched types |
| `query_topk::sort_results_matches_order_cmp_on_text_blob_real_mixed_and_duplicate_ordinals` | variant guess: .First for None of ['JoinKind', 'NullPlacement', 'Fts5ColumnScope'] |
| `query_topk::unified_radix_sort_matches_order_cmp_on_large_msd_runs_all_equal_ties_aliases_and_nocase` | variant guess: .NoCase for None of ['Collation'] |
| `session_statement::fast_range_serves_bound_and_literal_rowid_ranges_with_affinity_overflow_reverse_and_limit` | C interface: abi_integer |
| `session_statement::abi_trusted_schema_preserves_diagnostics_skips_sql_lease_and_ticks_semantics_only_on_change` | C interface: BSQLITE_OPEN_CREATE |
| `sql_lexer::keyed_registry_handles_open_prepare_step_and_retire_cleanly` | C interface: ChildCall |
<!-- pending:end -->
