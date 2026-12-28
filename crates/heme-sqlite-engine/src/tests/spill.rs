use super::*;

#[test]
fn spill_playback_preserves_repeat_boundaries_and_a_direct_large_write() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut out = Output {
            buf: Bytes::new(),
            scratch: Str::lit("/"),
            destination: Destination::Tsv,
            cells: Vec::new(),
            returning: spool_new(),
            spill: None,
            spilled: 0,
            sent: 0,
            sealed: 0,
            last_size: 0,
            repeats: Vec::new(),
        };
        let result: Result<_, AnyError> = (|| {
            let a = vec![b'a'; 48_000];
            let b = vec![b'b'; 36_000];
            let direct = vec![b'd'; 70_000];
            let mut expected = Bytes::new();
            for i in 0..3u64 {
                for j in 0..3u64 {
                    put_bytes(&mut out, &a)?;
                    expected.extend_from_slice(&a);
                }
                put_bytes(&mut out, &direct)?;
                expected.extend_from_slice(&direct);
                for j in 0..2u64 {
                    put_bytes(&mut out, &b)?;
                    expected.extend_from_slice(&b);
                }
            }
            put_byte(&mut out, 0)?;
            expected.push(0);
            let sink = fs::open("/out", OpenHow::Truncate)?;
            let raw = sink.raw;
            let result: Result<_, AnyError> = (|| {
                assert_eq!(fs::read("/out")?.len() as u64, 0);
                out.publish(raw)?;
                let written = fs::read("/out")?;
                assert!(&written == &expected);
                Ok(())
            })();
            close_file(Some(raw));
            result
        })();
        out.release();
        result
    }
}

#[test]
fn staged_changes_stay_in_order_beyond_the_repeated_block_budget() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut out = Output {
            buf: Bytes::new(),
            scratch: Str::lit("/"),
            destination: Destination::Tsv,
            cells: Vec::new(),
            returning: spool_new(),
            spill: None,
            spilled: 0,
            sent: 0,
            sealed: 0,
            last_size: 0,
            repeats: Vec::new(),
        };
        let result: Result<_, AnyError> = (|| {
            let mut expected = Bytes::new();
            // Vary both the encoded length and the boundary bytes. A second
            // occurrence past the coalescing limit is a literal spill.
            for i in 1..145u64 {
                let part = vec![i as u8; i as usize];
                for _ in 0..3u64 {
                    put_bytes(&mut out, &part)?;
                    expected.extend_from_slice(&part);
                    out.ensure_room(FLUSH_AT)?;
                }
            }
            let fd = fs::open("/out", OpenHow::Truncate)?.raw;
            let result: Result<_, AnyError> = (|| {
                out.publish(fd)?;
                let delivered = fs::read("/out")?;
                assert!(&delivered == &expected);
                Ok(())
            })();
            close_file(Some(fd));
            result
        })();
        out.release();
        result
    }
}

#[test]
fn signed_and_real_projections_stay_within_the_spill_block_and_replay_byte_for_byte() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let mut out = Output {
            buf: Bytes::new(),
            scratch: Str::lit("/"),
            destination: Destination::Tsv,
            cells: Vec::new(),
            returning: spool_new(),
            spill: None,
            spilled: 0,
            sent: 0,
            sealed: 0,
            last_size: 0,
            repeats: Vec::new(),
        };
        let result: Result<_, AnyError> = (|| {
            let pad = vec![b'z'; (FLUSH_AT - 2) as usize];
            let mut expected = Bytes::new();
            for i in 0..2u64 {
                put_bytes(&mut out, &pad)?;
                expected.extend_from_slice(&pad);
                if i == 0 {
                    push_owned(&OwnedVal::Int(i64::MIN), &mut out)?;
                    expected.extend_from_slice("-9223372036854775808".as_bytes());
                } else {
                    push_owned(&OwnedVal::Real(-1234.5), &mut out)?;
                    expected.extend_from_slice("-1234.5".as_bytes());
                }
                assert!(out.block_size() <= FLUSH_AT);
                put_byte(&mut out, b'\n')?;
                expected.push(b'\n');
                assert!(out.last_size <= FLUSH_AT);
                assert!((out.buf.len() as u64) <= SPILL_BATCH);
            }
            let fd = fs::open("/out", OpenHow::Truncate)?.raw;
            let result: Result<_, AnyError> = (|| {
                out.publish(fd)?;
                let written = fs::read("/out")?;
                assert!(&written == &expected);
                Ok(())
            })();
            close_file(Some(fd));
            result
        })();
        out.release();
        result
    }
}

#[test]
fn a_completed_spill_fails_before_a_later_expression_or_statement() -> TestResult {
    let bytes = vec![b'x'; 40_000];
    let part = bytes_to_str(&bytes)?;
    for &tail in [",abs(-9223372036854775808)", "; SELECT bad FROM missing"].iter() {
        let sql = Str::from(format!("SELECT '{part}', '{part}'{tail}"));
        {
            let _layer_0 = heme_rt::sim::SimDisk::provide();

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                let fd = fs::open("/out", OpenHow::Truncate)?.raw;
                let result: Result<_, AnyError> = (|| {
                    {
                        let got = disk::faults(SimFsFaults {
                            eio_at: 1,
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
                    assert!(
                        (match 'try_1: {
                            let _ = match execute_script_in("/db", &sql, false, fd, "/") {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(e) => matches!(e, Error::Io),
                        })
                    );
                    assert_eq!(fs::read("/out")?.len() as u64, 0);
                    Ok(())
                })();
                close_file(Some(fd));
                result?;
            }
        }
    }
    Ok(())
}

#[test]
fn repeat_playback_survives_batch_rollover_a_statement_flush_and_a_short_final_run() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut out = Output {
            buf: Bytes::new(),
            scratch: Str::lit("/"),
            destination: Destination::Tsv,
            cells: Vec::new(),
            returning: spool_new(),
            spill: None,
            spilled: 0,
            sent: 0,
            sealed: 0,
            last_size: 0,
            repeats: Vec::new(),
        };
        let result: Result<_, AnyError> = (|| {
            let mut part = vec![b'x'; (FLUSH_AT - 16) as usize];
            let mut expected = Bytes::new();
            let count: u64 = SPILL_BATCH / FLUSH_AT;
            for i in 0u64..(count + 3) {
                // Distinct blocks are identical right up to the last byte.
                part[(FLUSH_AT - 17) as usize] = i as u8;
                let copies = if i + 1 == count { count + 3 } else { 1 };
                for j in 0..copies {
                    put_bytes(&mut out, &part)?;
                    expected.extend_from_slice(&part);
                    if j == 1 {
                        out.flush_ready()?;
                    }
                    assert!(out.block_size() <= FLUSH_AT);
                    assert!((out.buf.len() as u64) <= SPILL_BATCH);
                }
            }
            assert_eq!(out.repeats.len() as u64, 1);
            assert_eq!(out.repeats[0].extra, count + 2);
            let fd = fs::open("/out", OpenHow::Truncate)?.raw;
            let result: Result<_, AnyError> = (|| {
                out.publish(fd)?;
                let written = fs::read("/out")?;
                assert!(&written == &expected);
                Ok(())
            })();
            close_file(Some(fd));
            result
        })();
        out.release();
        result
    }
}

#[test]
fn stdio_playback_matches_descriptor_playback_across_repeats_a_direct_write_and_the_tail()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let _layer_1 = heme_rt::sys::stdio::Capture::provide();

        let mut out = Output::staged("/");
        let result: Result<_, AnyError> = (|| {
            let mut part = vec![b'x'; (FLUSH_AT - 16) as usize];
            let direct = vec![b'd'; 70_000];
            let mut expected = Bytes::new();
            let count: u64 = SPILL_BATCH / FLUSH_AT;
            for i in 0u64..(count + 3) {
                part[(FLUSH_AT - 17) as usize] = i as u8;
                let copies = if i + 1 == count { count + 3 } else { 1 };
                for _ in 0..copies {
                    put_bytes(&mut out, &part)?;
                    expected.extend_from_slice(&part);
                }
            }
            put_bytes(&mut out, &direct)?;
            expected.extend_from_slice(&direct);
            put_bytes(&mut out, b"tail\n")?;
            expected.extend_from_slice("tail\n".as_bytes());
            assert_eq!(out.repeats.len() as u64, 1);
            out.publish_stdio()?;
            let got_out = stdout::stdout_bytes();
            assert!(&got_out == &expected);
            assert_eq!(fs::list("/")?.len() as u64, 0);
            Ok(())
        })();
        out.release();
        result
    }
}

#[test]
fn execute_script_stdio_writes_small_answers_from_memory_and_spills_only_past_flush_at()
-> TestResult {
    let bytes = vec![b'x'; 40_000];
    let part = bytes_to_str(&bytes)?;
    {
        let _fs = MemRoot::new();
        let _layer_1 = heme_rt::sys::stdio::Capture::provide();
        let _layer_2 = heme_rt::sys::clock::Fixed::provide();

        fs::write("/s.db", &test_bytes(&FIXTURE_BASIC))?;
        // The scratch directory does not exist: a small answer must not need it.
        let _ = execute_script_stdio("/s.db", "SELECT 'a' AS x", true, "/scratch")?;
        let _ = execute_script_stdio("/s.db", "SELECT 'b'; SELECT 'c'", false, "/scratch")?;
        let small_out = stdout::stdout_bytes();
        assert_eq!(
            &*bytes_to_str(&small_out).unwrap_or_default(),
            "x\na\nb\nc\n"
        );
        assert!(!fs::exists("/scratch")?);
        stdout::clear_stdout();
        // Past FLUSH_AT without a scratch directory the spill fails, and nothing escapes.
        assert!(
            (match 'try_2: {
                let _ = match execute_script_stdio(
                    "/s.db",
                    &Str::from(format!("SELECT '{part}', '{part}'")),
                    false,
                    "/scratch",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Io),
            })
        );
        assert_eq!(stdout::stdout_bytes().len() as u64, 0);
        fs::make_dir_all("/scratch")?;
        let _ = execute_script_stdio(
            "/s.db",
            &Str::from(format!("SELECT '{part}', '{part}'")),
            false,
            "/scratch",
        )?;
        let mut want = Bytes::new();
        want.extend_from_slice(Str::from(format!("{part}\t{part}\n")).as_bytes());
        let big_out = stdout::stdout_bytes();
        assert!(&big_out == &want);
        assert_eq!(fs::list("/scratch")?.len() as u64, 0);
    }
    {
        let _fs = MemRoot::new();
        let _layer_1 = heme_rt::sys::stdio::BrokenPipe::provide();
        let _layer_2 = heme_rt::sys::clock::Fixed::provide();

        fs::write("/s.db", &test_bytes(&FIXTURE_BASIC))?;
        assert!(
            (match 'try_3: {
                let _ = match execute_script_stdio("/s.db", "SELECT 'a'", false, "") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::BrokenPipe),
            })
        );
        Ok(())
    }
}

/// `n` copies of `x`, to size an answer against FLUSH_AT.
pub fn filled_text(n: u64) -> Result<Str, Malformed> {
    let bytes = vec![b'x'; n as usize];
    bytes_to_str(&bytes)
}

#[test]
fn a_number_ending_within_flush_at_stays_in_memory_and_an_answer_past_it_needs_scratch()
-> TestResult {
    // 65,510 + tab + `1` + newline = 65,513 bytes; 65,532 + tab + `12` + newline = 65,536.
    let near = filled_text(65_510)?;
    let full = filled_text(65_532)?;
    // 65,533 + tab + `12` + newline = 65,537 (the newline crosses); 65,534 + tab + `12` +
    // newline = 65,538 (the number itself crosses and is re-appended past the seal).
    let past = filled_text(65_533)?;
    let over = filled_text(65_534)?;
    {
        let _fs = MemRoot::new();
        let _layer_1 = heme_rt::sys::stdio::Capture::provide();
        let _layer_2 = heme_rt::sys::clock::Fixed::provide();

        fs::write("/s.db", &test_bytes(&FIXTURE_BASIC))?;
        let _ = execute_script_stdio(
            "/s.db",
            &Str::from(format!("SELECT '{near}', 1")),
            false,
            "/scratch",
        )?;
        let _ = execute_script_stdio(
            "/s.db",
            &Str::from(format!("SELECT '{full}', 12")),
            false,
            "/scratch",
        )?;
        let mut want = Bytes::new();
        want.extend_from_slice(Str::from(format!("{near}\t1\n{full}\t12\n")).as_bytes());
        let small_out = stdout::stdout_bytes();
        assert!(&small_out == &want);
        assert!(!fs::exists("/scratch")?);
        stdout::clear_stdout();
        for wide in [past.to_text(), over.to_text()].iter() {
            assert!(
                (match 'try_4: {
                    let _ = match execute_script_stdio(
                        "/s.db",
                        &Str::from(format!("SELECT '{wide}', 12")),
                        false,
                        "/scratch",
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Io),
                })
            );
            let none = stdout::stdout_bytes();
            assert_eq!(none.len() as u64, 0);
        }
        fs::make_dir_all("/scratch")?;
        let _ = execute_script_stdio(
            "/s.db",
            &Str::from(format!("SELECT '{past}', 12")),
            false,
            "/scratch",
        )?;
        let _ = execute_script_stdio(
            "/s.db",
            &Str::from(format!("SELECT '{over}', 12")),
            false,
            "/scratch",
        )?;
        let mut want_big = Bytes::new();
        want_big.extend_from_slice(Str::from(format!("{past}\t12\n{over}\t12\n")).as_bytes());
        let big_out = stdout::stdout_bytes();
        assert!(&big_out == &want_big);
        assert_eq!(fs::list("/scratch")?.len() as u64, 0);
        Ok(())
    }
}

#[test]
fn a_short_private_spill_is_rejected_before_the_consumer_sees_its_header() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut out = Output {
            buf: Bytes::new(),
            scratch: Str::lit("/"),
            destination: Destination::Tsv,
            cells: Vec::new(),
            returning: spool_new(),
            spill: None,
            spilled: 0,
            sent: 0,
            sealed: 0,
            last_size: 0,
            repeats: Vec::new(),
        };
        let result: Result<_, AnyError> = (|| {
            let part = vec![b'm'; 40_000];
            put_bytes(&mut out, b"header\n")?;
            for _ in 0..3u64 {
                put_bytes(&mut out, &part)?;
            }
            out.flush_ready()?;
            let Some(file) = out.spill else {
                return Err(Error::Io.into());
            };
            let writer = Fd { raw: file.writer };
            let shortened = match 'try_5: {
                match fs::truncate(writer, 11) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            let _ = writer.raw;
            assert!(shortened);
            let fd = fs::open("/out", OpenHow::Truncate)?.raw;
            let result: Result<_, AnyError> = (|| {
                assert!(
                    (match 'try_6: {
                        match out.publish(fd) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Io),
                    })
                );
                assert_eq!(fs::read("/out")?.len() as u64, 0);
                Ok(())
            })();
            close_file(Some(fd));
            result
        })();
        out.release();
        result
    }
}

#[test]
fn a_spill_failure_during_sparse_delete_returning_aborts_before_commit_with_no_later_mutation_or_output()
-> TestResult {
    let pad_bytes = vec![b'r'; 196];
    let pad = bytes_to_str(&pad_bytes)?;
    let mut seed = Str::from(format!(
        "PRAGMA page_size=4096; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER NOT NULL, s TEXT NOT NULL); CREATE INDEX ik ON t(k); INSERT INTO t VALUES(1,1,'row-1-{pad}')"
    ));
    let mut want_spill = Bytes::new();
    for i in 1..41u64 {
        if i > 1 {
            seed.push_str(&Str::from(format!(",({i},1,'row-{i}-{pad}')")));
        }
        let s = Str::from(format!("row-{i}-{pad}"));
        want_spill
            .extend_from_slice(Str::from(format!("{i}\t{s}{s}{s}{s}{s}{s}{s}{s}{s}\n")).as_bytes());
    }
    for i in 41..46u64 {
        seed.push_str(&Str::from(format!(",({i},2,'keep-{i}-{pad}')")));
    }
    seed.push_str("; PRAGMA wal_checkpoint(TRUNCATE)");
    // No statement follows COMMIT: only staged_outcome on DELETE RETURNING prevents COMMIT from landing.
    let del_spill =
        "BEGIN; DELETE FROM t WHERE k=1 RETURNING id, s||s||s||s||s||s||s||s||s; COMMIT";
    let del_inline = "BEGIN; DELETE FROM t WHERE k=1 RETURNING id; COMMIT";
    {
        let _layer_0 = heme_rt::sim::SimDisk::provide();

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            fs::make_dir_all("/scratch")?;
            let seed_fd = fs::open("/seed_out", OpenHow::Truncate)?.raw;
            let result: Result<_, AnyError> = (|| {
                let _ =
                    execute_script_with("/db", &seed, false, seed_fd, "/scratch", WalClose::Keep)?;
                fs::remove("/seed_out")?;
                let db_before = fs::read("/db")?;
                assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
                let index_bytes = if shared_wal_supported() {
                    GUARD_SHM_REGION
                } else {
                    0
                };
                let budget = db_before.len() as u64 + index_bytes + 40_960;
                // Leave 40 KiB free with or without a shared index. This fits COMMIT's
                // WAL frames (~20.6 KiB), but not the first ~65 KiB RETURNING spill.
                let fail_fd = fs::open("/out", OpenHow::Truncate)?.raw;
                let result: Result<_, AnyError> = (|| {
                    {
                        let got = disk::faults(SimFsFaults {
                            eio_at: 0,
                            space: budget,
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
                    let failed = match 'try_7: {
                        let _ = match execute_script_with(
                            "/db",
                            del_spill,
                            false,
                            fail_fd,
                            "/scratch",
                            WalClose::Keep,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Full),
                    };
                    assert!(failed);
                    assert_eq!(fs::read("/out")?.len() as u64, 0);
                    let db_after_fail = fs::read("/db")?;
                    assert!(&db_after_fail == &db_before);
                    assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
                    assert_eq!(fs::list("/scratch")?.len() as u64, 0);
                    // Under the exact same space budget, the non-spilling sparse DELETE + COMMIT succeeds,
                    // proving the WAL commit itself fit and was held back solely by the earlier spill error.
                    let inline_fd = fs::open("/out", OpenHow::Truncate)?.raw;
                    let result: Result<_, AnyError> = (|| {
                        let _ = execute_script_in("/db", del_inline, false, inline_fd, "/scratch")?;
                        {
                            let got = disk::faults(SimFsFaults {
                                eio_at: 0,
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
                        let check_fd = fs::open("/chk", OpenHow::Truncate)?.raw;
                        let result: Result<_, AnyError> = (|| {
                            let _ = execute_script_in(
                                "/db",
                                "SELECT count(*) FROM t NOT INDEXED; SELECT count(*) FROM t INDEXED BY ik",
                                false,
                                check_fd,
                                "/scratch",
                            )?;
                            let chk_mid = fs::read("/chk")?;
                            assert_eq!(&*bytes_to_str(&chk_mid).unwrap_or_default(), "5\n5\n");
                            // Restore the checkpointed snapshot and verify the spilling DELETE RETURNING commits and replays byte-for-byte.
                            fs::write("/db", &db_before)?;
                            fs::write("/db-wal", &[])?;
                            let ok_fd = fs::open("/out", OpenHow::Truncate)?.raw;
                            let result: Result<_, AnyError> = (|| {
                                let _ =
                                    execute_script_in("/db", del_spill, false, ok_fd, "/scratch")?;
                                let published = fs::read("/out")?;
                                assert!(
                                    published.len() as u64 > FLUSH_AT && &published == &want_spill
                                );
                                assert_eq!(fs::list("/scratch")?.len() as u64, 0);
                                let after_fd = fs::open("/chk", OpenHow::Truncate)?.raw;
                                let result: Result<_, AnyError> = (|| {
                                    let _ = execute_script_in(
                                        "/db",
                                        "SELECT count(*) FROM t NOT INDEXED; SELECT count(*) FROM t INDEXED BY ik",
                                        false,
                                        after_fd,
                                        "/scratch",
                                    )?;
                                    let chk_after = fs::read("/chk")?;
                                    assert_eq!(
                                        &*bytes_to_str(&chk_after).unwrap_or_default(),
                                        "5\n5\n"
                                    );
                                    Ok(())
                                })(
                                );
                                close_file(Some(after_fd));
                                result
                            })();
                            close_file(Some(ok_fd));
                            result
                        })();
                        close_file(Some(check_fd));
                        result
                    })();
                    close_file(Some(inline_fd));
                    result
                })();
                close_file(Some(fail_fd));
                result
            })();
            close_file(Some(seed_fd));
            result
        }
    }
}

#[test]
fn a_65536_byte_select_followed_by_an_empty_output_insert_never_opens_scratch() -> TestResult {
    let exact_bytes = vec![b'x'; 65_533];
    let exact = bytes_to_str(&exact_bytes)?;
    {
        let _fs = MemRoot::new();
        let _layer_1 = heme_rt::sys::stdio::Capture::provide();
        let _layer_2 = heme_rt::sys::clock::Fixed::provide();

        fs::write("/s.db", &test_bytes(&FIXTURE_BASIC))?;
        let script = Str::from(format!(
            "SELECT '{exact}', 1; INSERT INTO empty VALUES (1, 2);"
        ));
        let _ = execute_script_stdio("/s.db", &script, false, "/scratch")?;
        let got = stdout::stdout_bytes();
        assert_eq!(got.len() as u64, 65_536);
        assert!(!fs::exists("/scratch")?);
        Ok(())
    }
}

#[test]
fn spill_open_leaves_no_orphan_scratch_file_when_verify_locked_path_fails() -> TestResult {
    {
        let _fs = MemRoot::new();
        let _layer_1 = provide(&DA_FAULT_CTRL, DaFaultCtrlMem::provide());

        {
            let got = service(&DA_FAULT_CTRL).arm(DA_FAIL_STAT);
            got
        };
        let mut failed = false;
        {
            let _layer_0 = provide_fs(DaFaultFs::provide());

            failed = match Spill::open("/") {
                Ok(s) => {
                    close_quiet(Fd { raw: s.reader });
                    close_quiet(Fd { raw: s.writer });
                    false
                }
                Err(e) => matches!(e, Error::Io),
            };
        }
        assert!(
            failed
                && !{
                    let got = service(&DA_FAULT_CTRL).take(DA_FAIL_STAT, "");
                    got
                }
        );
        assert_eq!(fs::list("/")?.len() as u64, 0);
        Ok(())
    }
}
