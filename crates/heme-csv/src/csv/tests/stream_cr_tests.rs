//! Ported from `pkg/csv/stream_cr_tests.blood`.
use super::support::*;

fn assert_cr_row_2(s: &RecSink, idx: usize, f0: &[u8], f1: &[u8]) {
    assert!(idx < s.rows.len());
    assert_eq!(s.rows[idx].len(), 2);
    assert_eq!(&s.rows[idx][0], f0);
    assert_eq!(&s.rows[idx][1], f1);
}

#[test]
fn feed_sink_emits_complete_bare_cr_record_after_crlf_prefix_instead_of_buffering_it() -> Result<()>
{
    let opts = Options::RFC4180;
    let mut r = StreamReader::new(opts);
    let mut s = rec_sink_new(true);
    let st1 = r.feed_sink(b"x,y\r\na,b\rc", &mut s)?;
    assert_eq!(
        st1,
        ScanStats {
            rows: 2,
            fields: 4,
            line: 3
        }
    );
    assert_eq!(r.buffered_bytes(), 1);
    assert_eq!(r.consumed_bytes(), 9);
    assert_eq!(s.rows.len(), 2);
    assert_cr_row_2(&s, 0, b"x", b"y");
    assert_cr_row_2(&s, 1, b"a", b"b");
    let st2 = r.feed_sink(b",d\n", &mut s)?;
    assert_eq!(
        st2,
        ScanStats {
            rows: 1,
            fields: 2,
            line: 4
        }
    );
    assert_eq!(r.buffered_bytes(), 0);
    assert_eq!(r.consumed_bytes(), 13);
    assert_eq!(s.rows.len(), 3);
    assert_cr_row_2(&s, 2, b"c", b"d");
    let st3 = r.finish_sink(&mut s)?;
    assert_eq!(
        st3,
        ScanStats {
            rows: 0,
            fields: 0,
            line: 4
        }
    );
    assert_eq!(r.buffered_bytes(), 0);
    Ok(())
}

#[test]
fn feed_sink_preserves_chunk_split_crlf_and_trailing_bare_cr_until_next_byte_or_finish()
-> Result<()> {
    let opts = Options::RFC4180;
    // Chunk-split CRLF with no preceding LF.
    let mut r1 = StreamReader::new(opts);
    let mut s1 = rec_sink_new(true);
    let a1 = r1.feed_sink(b"a,b\r", &mut s1)?;
    assert_eq!(
        a1,
        ScanStats {
            rows: 0,
            fields: 0,
            line: 1
        }
    );
    assert_eq!(r1.buffered_bytes(), 4);
    let a2 = r1.feed_sink(b"\nc,d\n", &mut s1)?;
    assert_eq!(
        a2,
        ScanStats {
            rows: 2,
            fields: 4,
            line: 3
        }
    );
    assert_eq!(r1.buffered_bytes(), 0);
    assert_eq!(s1.rows.len(), 2);
    assert_cr_row_2(&s1, 0, b"a", b"b");
    assert_cr_row_2(&s1, 1, b"c", b"d");
    assert_eq!(
        r1.finish_sink(&mut s1)?,
        ScanStats {
            rows: 0,
            fields: 0,
            line: 3
        }
    );
    // Chunk-split CRLF after an earlier CRLF record.
    let mut r2 = StreamReader::new(opts);
    let mut s2 = rec_sink_new(true);
    let b1 = r2.feed_sink(b"x,y\r\na,b\r", &mut s2)?;
    assert_eq!(
        b1,
        ScanStats {
            rows: 1,
            fields: 2,
            line: 2
        }
    );
    assert_eq!(r2.buffered_bytes(), 4);
    let b2 = r2.feed_sink(b"\nc,d\n", &mut s2)?;
    assert_eq!(
        b2,
        ScanStats {
            rows: 2,
            fields: 4,
            line: 4
        }
    );
    assert_eq!(r2.buffered_bytes(), 0);
    assert_eq!(s2.rows.len(), 3);
    assert_cr_row_2(&s2, 0, b"x", b"y");
    assert_cr_row_2(&s2, 1, b"a", b"b");
    assert_cr_row_2(&s2, 2, b"c", b"d");
    // Trailing CR finalized by finish_sink becomes a bare-CR record terminator.
    let mut r3 = StreamReader::new(opts);
    let mut s3 = rec_sink_new(true);
    let c1 = r3.feed_sink(b"x,y\r\na,b\r", &mut s3)?;
    assert_eq!(
        c1,
        ScanStats {
            rows: 1,
            fields: 2,
            line: 2
        }
    );
    assert_eq!(r3.buffered_bytes(), 4);
    let c2 = r3.finish_sink(&mut s3)?;
    assert_eq!(
        c2,
        ScanStats {
            rows: 1,
            fields: 2,
            line: 3
        }
    );
    assert_eq!(r3.buffered_bytes(), 0);
    assert_eq!(r3.consumed_bytes(), 9);
    assert_eq!(s3.rows.len(), 2);
    assert_cr_row_2(&s3, 0, b"x", b"y");
    assert_cr_row_2(&s3, 1, b"a", b"b");
    Ok(())
}

#[test]
fn feed_sink_handles_pure_bare_cr_records_and_bare_cr_followed_by_trailing_cr() -> Result<()> {
    let opts = Options::RFC4180;
    // Pure bare-CR records with trailing partial record.
    let mut r1 = StreamReader::new(opts);
    let mut s1 = rec_sink_new(true);
    let st1 = r1.feed_sink(b"a,b\rc,d\re", &mut s1)?;
    assert_eq!(
        st1,
        ScanStats {
            rows: 2,
            fields: 4,
            line: 3
        }
    );
    assert_eq!(r1.buffered_bytes(), 1);
    let st2 = r1.finish_sink(&mut s1)?;
    assert_eq!(
        st2,
        ScanStats {
            rows: 1,
            fields: 1,
            line: 3
        }
    );
    assert_eq!(r1.buffered_bytes(), 0);
    assert_eq!(s1.rows.len(), 3);
    assert_cr_row_2(&s1, 0, b"a", b"b");
    assert_cr_row_2(&s1, 1, b"c", b"d");
    assert!(s1.rows[2].len() == 1 && &s1.rows[2][0] == b"e");
    // Bare-CR record followed immediately by an ambiguous trailing CR that completes into CRLF.
    let mut r2 = StreamReader::new(opts);
    let mut s2 = rec_sink_new(true);
    let t1 = r2.feed_sink(b"x,y\r\na,b\r\r", &mut s2)?;
    assert_eq!(
        t1,
        ScanStats {
            rows: 2,
            fields: 4,
            line: 3
        }
    );
    assert_eq!(r2.buffered_bytes(), 1);
    let t2 = r2.feed_sink(b"\nz\n", &mut s2)?;
    assert_eq!(
        t2,
        ScanStats {
            rows: 2,
            fields: 1,
            line: 5
        }
    );
    assert_eq!(r2.buffered_bytes(), 0);
    assert_eq!(s2.rows.len(), 4);
    assert_eq!(s2.rows[2].len(), 0);
    assert!(s2.rows[3].len() == 1 && &s2.rows[3][0] == b"z");
    Ok(())
}

#[test]
fn feed_sink_matches_feed_count_on_256b_crlf_prefix_with_trailing_bare_cr_record() -> Result<()> {
    let opts = Options::RFC4180;
    let mut buf = Vec::<u8>::with_capacity(320);
    for _ in 0..60 {
        buf.extend_from_slice(b"x,y\r\n");
    }
    buf.extend_from_slice(b"a,b\rc");
    let data = &buf;
    assert_eq!(data.len(), 305);
    let mut rs = StreamReader::new(opts);
    let mut s = rec_sink_new(true);
    let st = rs.feed_sink(data, &mut s)?;
    let mut rc = StreamReader::new(opts);
    let cnt = rc.feed_count(data)?;
    assert_eq!(
        st,
        ScanStats {
            rows: 61,
            fields: 122,
            line: 62
        }
    );
    assert_eq!(cnt, 61);
    assert!(rs.buffered_bytes() == 1 && rc.buffered_bytes() == 1);
    assert_cr_row_2(&s, 60, b"a", b"b");
    let end_st = rs.finish_sink(&mut s)?;
    let end_cnt = rc.finish_count()?;
    assert_eq!(
        end_st,
        ScanStats {
            rows: 1,
            fields: 1,
            line: 62
        }
    );
    assert_eq!(end_cnt, 1);
    assert!(rs.buffered_bytes() == 0 && rc.buffered_bytes() == 0);
    assert!(s.rows.len() == 62 && s.rows[61].len() == 1 && &s.rows[61][0] == b"c");
    Ok(())
}
