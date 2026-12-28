use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use.
#[test]
fn delete_leaf_a_fixed_replacement_preserves_every_other_page_and_wraps_the_original_counter()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&Str::from(format!(
            "{}; PRAGMA journal_mode=DELETE",
            edit_seed(1200)
        )))?;
        let mut old = fs::read("/db")?;
        put_be32(&mut old, 24, 0xffff_ffff);
        put_be32(&mut old, 92, 0xffff_ffff);
        put_be32(&mut old, 96, 3_054_000);
        fs::write("/db", &old)?;
        let edit = "BEGIN IMMEDIATE; UPDATE t SET v='read' WHERE id=1111 RETURNING v; COMMIT";
        assert_eq!(&*write_test_script(edit)?, "read\n");
        let after = fs::read("/db")?;
        assert!(after.len() == old.len() && !fs::exists("/db-journal")?);
        put_be32(&mut old, 24, 0);
        put_be32(&mut old, 92, 0);
        put_be32(&mut old, 96, 3_055_000);
        assert!(&(&old)[..512] == &(&after)[..512]);
        let mut changed: u64 = 0;
        for i in 1..(old.len() as u64 / 512) {
            let at = i * 512;
            if &(&old)[at as usize..(at + 512) as usize]
                == &(&after)[at as usize..(at + 512) as usize]
            {
                continue;
            }
            assert_eq!(after[at as usize], PAGE_LEAF_TABLE);
            changed += 1;
        }
        assert_eq!(changed, 1);
        assert_eq!(
            &*write_test_script("SELECT v FROM t INDEXED BY desc_k WHERE k=1111")?,
            "read\n"
        );
        Ok(())
    }
}

#[test]
fn delete_leaf_each_i_o_failure_suppresses_returning_and_restart_sees_a_valid_commit_boundary()
-> TestResult {
    if target_os() as u8 == 2 {
        return Ok(());
    }
    let db = {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT); INSERT INTO t VALUES(1,'old')",
        )?;
        fs::read("/db")?
    };
    // Seed write, then header and two records, sync, arm, sync, directory,
    // leaf, page one, main sync, unlink, directory. SimDisk counts writes
    // and syncs. The final directory failure may lose the unlink on crash.
    for cut in 2..13u64 {
        for &land in [0u64, 1, 2].iter() {
            {
                let _layer_0 = heme_rt::sim::SimDisk::provide();

                {
                    let _layer_0 = heme_rt::sys::SimFs::provide();

                    fs::write("/db", &db)?;
                    {
                        let got = disk::faults(SimFsFaults {
                            eio_at: cut,
                            space: 0,
                            eintr_mask: 0,
                            read_eio_at: 0,
                            meta_eio_at: 0,
                            short_write_at: 0,
                            drop_dirty_on_sync_eio: false,
                            ordered_volatile: false,
                            subsector_tear: false,
                        });
                        got
                    };
                    let refused = match 'try_1: {
                        let _ = match write_test_script(
                            "UPDATE t SET v='new' WHERE id=1 RETURNING v",
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Io),
                    };
                    assert!(refused && fs::stat("/out")?.len == 0);
                }
                let mut tape = Tape::replaying(&[land % 2, land, 38, land, 5, 0]);
                {
                    let got = disk::crash_from(&mut tape);
                    got
                };
                {
                    let _layer_0 = heme_rt::sys::SimFs::provide();

                    let value = write_test_script("SELECT v FROM t")?;
                    assert!(
                        value
                            == *(if cut == 12 && land == 1 {
                                Str::lit("new\n")
                            } else {
                                Str::lit("old\n")
                            })
                    );
                    let _ = write_test_script("UPDATE t SET v='end' WHERE id=1")?;
                    assert_eq!(&*write_test_script("SELECT v FROM t")?, "end\n");
                    assert!(!fs::exists("/db-journal")?);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn delete_leaf_a_later_savepoint_growth_or_indexed_write_promotes_evaluated_values_once()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER UNIQUE, v TEXT); INSERT INTO t VALUES(1,3,'ab'),(2,4,'cd')",
        )?;
        let sql = "UPDATE t SET v='ef' WHERE id=1; BEGIN; UPDATE t SET v='xy' WHERE id=2; SAVEPOINT a; UPDATE t SET k=9,v='longer' WHERE id=1; ROLLBACK TO a; UPDATE t SET k=7 WHERE id=2; COMMIT";
        let _ = write_test_script(sql)?;
        assert_eq!(
            &*write_test_script("SELECT * FROM t ORDER BY id")?,
            "1\t3\tef\n2\t7\txy\n"
        );
        let rejected = match 'try_2: {
            let _ = match write_test_script(
                "UPDATE t SET v='pq' WHERE id=1 RETURNING id; BEGIN; UPDATE t SET v='longer' WHERE id=1; UPDATE t SET k=7 WHERE id=1; COMMIT",
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Constraint),
        };
        assert!(rejected && fs::stat("/out")?.len == 0);
        assert_eq!(
            &*write_test_script("SELECT * FROM t ORDER BY id")?,
            "1\t3\tpq\n2\t7\txy\n"
        );
        assert!(!fs::exists("/db-journal")?);
        Ok(())
    }
}

#[test]
fn delete_leaf_distinct_table_roots_cannot_share_the_page_to_overwrite() -> TestResult {
    if target_os() as u8 == 2 {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        let mut values = Str::lit("(1,'old')");
        for i in 2u64..145 {
            values.push_str(&Str::from(format!(",({i},'old')")));
        }
        let columns = "(id INTEGER PRIMARY KEY, v TEXT)";
        let tables = Str::from(format!("CREATE TABLE a{columns}; CREATE TABLE b{columns}"));
        let _ = write_test_script(&Str::from(format!(
            "PRAGMA page_size=512; BEGIN; {tables}; INSERT INTO a VALUES{values}; INSERT INTO b VALUES{values}; COMMIT"
        )))?;
        let mut image = fs::read("/db")?;
        assert!(image[512] == PAGE_INTERIOR_TABLE && image[1024] == PAGE_INTERIOR_TABLE);
        // Both walks remain ordered. Only a cross-table ownership check can
        // tell that updating the last row of a would also change b.
        let child = be32(&image, 512 + 8)?;
        assert_eq!(image[((child as u64 - 1) * 512) as usize], PAGE_LEAF_TABLE);
        put_be32(&mut image, 1024 + 8, child);
        fs::write("/db", &image)?;
        let refused = match 'try_3: {
            let _ = match write_test_script("UPDATE a SET v='new' WHERE id=144 RETURNING id") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        };
        assert!(refused && fs::stat("/out")?.len == 0);
        let after = fs::read("/db")?;
        assert!(&after == &image);
        assert!(!fs::exists("/db-journal")?);
        Ok(())
    }
}
