use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use.
// Physical order: odd pages descending, with unrelated pages between.
// Store the logical ordinal in the first four bytes of each payload.
pub fn descending_chain(n: u64) -> Vec<u8> {
    let mut img = bk_header_image(512, 2 * n + 1);
    for i in 0..n {
        let at = (n - i) * 1024;
        let next = if i + 1 < n {
            (2 * (n - i) - 1) as u32
        } else {
            0
        };
        put_be32(&mut img, at, next);
        put_be32(&mut img, at + 4, i as u32);
    }
    img
}

pub fn descending_tail(n: u64) -> RowTail {
    RowTail {
        over: true,
        first: (2 * n + 1) as u32,
        local: 39,
        total: 39 + 508 * n,
        avail: 39,
    }
}

#[test]
fn overflow_reader_seeking_beyond_the_link_budget_follows_the_remaining_real_links() -> TestResult {
    {
        let _fs = MemRoot::new();

        let n = 529u64;
        fs::write("/db", &descending_chain(n))?;
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let tail = descending_tail(n);
        let mut r = overflow_reader_start(tail);
        r.head = tail.first;
        let mut out = Bytes::new();
        for &i in [528u64, 0, 516, 512, 511, 1, 528].iter() {
            let from = tail.local + i * 508;
            out.clear();
            overflow_reader_seek(&mut r, tail, usable(p), from);
            overflow_reader_range(&mut r, p, from, from + 4, RangeFormat::Raw, &mut out)?;
            assert!(out.len() == 4 && be32(&out, 0)? == i as u32);
            assert!(r.jumps.len() <= 512 && (p.io.read.len() as u64) <= WINDOW_BYTES);
        }
        // The rewinds must not rescan five hundred pages per field.
        assert!(p.requests < n + 50);
        Ok(())
    }
}

#[test]
fn overflow_reader_hidden_text_still_checks_the_last_link_past_the_jump_budget() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut img = descending_chain(529);
        put_be32(&mut img, 1024, 4);
        fs::write("/db", &img)?;
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let tail = descending_tail(529);
        let mut r = overflow_reader_start(tail);
        r.head = tail.first;
        let mut out = Bytes::new();
        assert!(
            (match 'try_1: {
                match overflow_reader_range(
                    &mut r,
                    p,
                    tail.local,
                    tail.total,
                    RangeFormat::Text,
                    &mut out,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        assert!(out.is_empty() && p.requests == 529);
        Ok(())
    }
}

#[test]
fn overflow_reader_a_committed_wal_page_wins_inside_a_retained_main_file_band() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut img = descending_chain(12);
        img[18] = 2;
        img[19] = 2;
        fs::write("/db", &img)?;
        let mut wal = h_wal_header(512, 7, 9);
        let (a, b) = wal_cksum(&(&wal)[..24], 0, 0, false);
        put_be32(&mut img, 18 * 512 + 4, 123456);
        let _ = h_wal_frame(
            &mut wal,
            19,
            25,
            &(&img)[(18 * 512) as usize..(19 * 512) as usize],
            7,
            9,
            a,
            b,
        );
        fs::write("/db-wal", &wal)?;
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let tail = descending_tail(12);
        let mut r = overflow_reader_start(tail);
        r.head = tail.first;
        let mut out = Bytes::new();
        let from = tail.local + 508 * 3;
        overflow_reader_range(&mut r, p, from, from + 4, RangeFormat::Raw, &mut out)?;
        assert_eq!(be32(&out, 0)?, 123456);
        overflow_reader_validate_to(&mut r, p, tail.total)?;
        overflow_reader_seek(&mut r, tail, usable(p), from);
        overflow_reader_range(&mut r, p, from, from + 4, RangeFormat::Raw, &mut out)?;
        assert_eq!(be32(&out, 4)?, 123456);
        Ok(())
    }
}
