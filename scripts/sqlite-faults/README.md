# sqlite-faults

Runs Blood's `bsqlite` and `heme-sqlite-engine` on the same databases, breaks the same file change in both, and compares what is left. It checks writing and recovery against the original, independently of the ported tests.

macOS only. It needs `cc`, `sqlite3`, Python 3 and the Blood binary. Without one of them it prints `SKIPPED` and exits with status 0.

```sh
scripts/build-blood.sh /tmp/blood hsqlite
cargo build --release -p heme-sqlite-engine --example engine
HEME_BLOOD_BIN=/tmp/blood/bin python3 scripts/sqlite-faults/compare.py target/release/examples/engine --scripts 5
```

`HEME_BLOOD_BIN` is the directory that holds `bsqlite`. Exit status is 1 when anything differs. A script takes from a few seconds to a minute. The same seed gives the same SQL, so `--first N --scripts 1` repeats one.

## What it does

1. A seed gives a random SQL script: inserts, updates, deletes, transactions, both journals, checkpoints, `VACUUM`. Blood runs the first part to make a database, and each engine gets a copy.
2. `fault.c` is loaded into both engines. It logs every call that changes a database file: writes, truncations, flushes, creations and removals.
3. For every change in turn, both engines run again with that change failing with `EIO`, failing with `ENOSPC`, stopped before it, or stopped after half a write.
4. These must be equal: exit status, output, message, the calls and their contents, and the database, WAL and journal files.
5. Both engines then open what is left. They must agree with each other, `integrity_check` must pass, and `sqlite3` must read the same totals.

## What it does not show

- Power loss. A killed process loses nothing the kernel already has, so flushes are logged and skipped. The order of writes and flushes is compared, but no write is lost.
- The `-shm` file. Its writes through a mapping cannot be seen, and its contents are not compared.
- More than one process at a time.
- WAL salts are random. They and the checksums over them are left out of the comparison.

## Safety

`compare.py` builds the library in its own temporary directory and sets `DYLD_INSERT_LIBRARIES` only for the children it starts. Nothing is installed, and no other process loads it. All databases are in the same temporary directory, which is removed at the end.
