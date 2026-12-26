use super::*;

#[test]
fn spill_playback_preserves_repeat_boundaries_and_a_direct_large_write() -> TestResult {
    {
        let _fs = MemRoot::new();
        let mut out = Output {
            buf: Bytes::new(),
            scratch: "/".to_string(),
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
            let raw = sink.0;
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
            scratch: "/".to_string(),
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
            let fd = fs::open("/out", OpenHow::Truncate)?.0;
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
            scratch: "/".to_string(),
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
            let fd = fs::open("/out", OpenHow::Truncate)?.0;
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
fn repeat_playback_survives_batch_rollover_a_statement_flush_and_a_short_final_run() -> TestResult {
    {
        let _fs = MemRoot::new();
        let mut out = Output {
            buf: Bytes::new(),
            scratch: "/".to_string(),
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
            let fd = fs::open("/out", OpenHow::Truncate)?.0;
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

/// `n` copies of `x`, to size an answer against FLUSH_AT.
pub fn filled_text(n: u64) -> Result<String, Malformed> {
    let bytes = vec![b'x'; n as usize];
    bytes_to_str(&bytes)
}

#[test]
fn a_short_private_spill_is_rejected_before_the_consumer_sees_its_header() -> TestResult {
    {
        let _fs = MemRoot::new();
        let mut out = Output {
            buf: Bytes::new(),
            scratch: "/".to_string(),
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
            let writer = Fd(file.writer);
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
            let _ = writer.0;
            assert!(shortened);
            let fd = fs::open("/out", OpenHow::Truncate)?.0;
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
