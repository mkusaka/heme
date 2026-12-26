use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use.
#[test]
fn full_checkpoint_reused_wal_and_a_later_normal_commit_survive_a_crash_after_checkpoint()
-> TestResult {
    for seed in 0..32u64 {
        {
            let _layer_0 = provide(&DISK, SimDisk::provide());

            {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                let _ = write_test_script(
                    "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; CREATE TABLE t(id INTEGER PRIMARY KEY, x INTEGER); INSERT INTO t VALUES(1,50); PRAGMA wal_checkpoint(TRUNCATE)",
                )?;
                let _ = write_test_script(
                    "PRAGMA synchronous=FULL; UPDATE t SET x=51 WHERE id=1; PRAGMA wal_checkpoint(RESTART); PRAGMA synchronous=NORMAL; UPDATE t SET x=52 WHERE id=1; PRAGMA wal_checkpoint(TRUNCATE)",
                )?;
            }
            {
                let got = service(&DISK).crash(seed);
                got
            };
            {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                assert_eq!(&*write_test_script("SELECT x FROM t")?, "52\n");
            }
        }
    }
    Ok(())
}

#[test]
fn reopening_a_wal_with_a_normal_commit_requires_durable_replay_before_copying_main() -> TestResult
{
    for seed in 0..16u64 {
        {
            let _layer_0 = provide(&DISK, SimDisk::provide());

            {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                let _ = write_test_script(
                    "PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES(16); PRAGMA wal_checkpoint(TRUNCATE)",
                )?;
                let _ = write_test_script(
                    "PRAGMA synchronous=NORMAL; UPDATE t SET x=17 WHERE rowid=1",
                )?;
                let _ = write_test_script("PRAGMA synchronous=FULL; PRAGMA wal_checkpoint(FULL)")?;
            }
            {
                let got = service(&DISK).crash(seed);
                got
            };
            {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                assert_eq!(&*write_test_script("SELECT x FROM t")?, "17\n");
            }
        }
    }
    Ok(())
}
