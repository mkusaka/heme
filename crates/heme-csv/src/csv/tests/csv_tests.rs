//! Ported from `pkg/csv/csv_tests.blood`.
use super::support::*;
/// What ends a visit early: an error, or the third record with three fields.
enum Stop {
    Csv(Error),
    At(usize),
}
impl From<Error> for Stop {
    fn from(e: Error) -> Stop {
        Stop::Csv(e)
    }
}
fn stop_at_three_fields(data: &[u8], opts: Options) -> Result<usize> {
    let mut seen = 0;
    let done = for_each_row(data, &opts, |row, _| {
        seen += 1;
        if row.fields == 3 {
            Err(Stop::At(seen))
        } else {
            Ok(())
        }
    });
    match done {
        Ok(()) => Ok(0),
        Err(Stop::At(seen)) => Ok(seen),
        Err(Stop::Csv(e)) => Err(e),
    }
}

pub const STRICT: Options = Options {
    strict_quotes: true,
    ..Options::RFC4180
};

pub const LAZY: Options = Options {
    track_lines: false,
    ..Options::RFC4180
};

pub const STRICT_LAZY: Options = Options {
    strict_quotes: true,
    track_lines: false,
    ..Options::RFC4180
};

pub const SEMI_SQ: Options = Options {
    delimiter: b';',
    quote: b'\'',
    ..Options::RFC4180
};

pub const SEMI_SQ_STRICT: Options = Options {
    delimiter: b';',
    quote: b'\'',
    strict_quotes: true,
    ..Options::RFC4180
};

pub const CAP0: Options = Options {
    max_field_bytes: 0,
    max_fields_per_row: 8,
    ..Options::RFC4180
};

pub const CAP2: Options = Options {
    max_field_bytes: 2,
    max_fields_per_row: 8,
    ..Options::RFC4180
};

pub const CAP3: Options = Options {
    max_field_bytes: 3,
    max_fields_per_row: 8,
    ..Options::RFC4180
};

pub const CAP4: Options = Options {
    max_field_bytes: 4,
    max_fields_per_row: 8,
    ..Options::RFC4180
};

pub const CAP20_LAZY: Options = Options {
    max_field_bytes: 20,
    track_lines: false,
    ..Options::RFC4180
};

pub const COLS0: Options = Options {
    max_field_bytes: 64,
    max_fields_per_row: 0,
    ..Options::RFC4180
};

pub const COLS1: Options = Options {
    max_field_bytes: 64,
    max_fields_per_row: 1,
    ..Options::RFC4180
};

pub const COLS2: Options = Options {
    max_field_bytes: 1024,
    max_fields_per_row: 2,
    ..Options::RFC4180
};

pub const COLS3_LAZY: Options = Options {
    max_fields_per_row: 3,
    track_lines: false,
    ..Options::RFC4180
};

pub const HUGE_CAPS: Options = Options {
    max_field_bytes: usize::MAX,
    max_fields_per_row: usize::MAX,
    ..Options::RFC4180
};

pub fn with_lines(o: Options, lines: LineTrack) -> Options {
    Options {
        track_lines: matches!(lines, LineTrack::On),
        ..o
    }
}

pub fn ref_unescape(data: &[u8], qch: u8, start: usize, end: usize) -> Vec<u8> {
    let mut out = Vec::<u8>::new();
    let lim = end.min(data.len());
    let mut i = start;
    while i < lim {
        let b = data[i];
        out.push(b);
        i += if b == qch && i + 1 < lim && data[i + 1] == qch {
            2
        } else {
            1
        };
    }
    out
}

pub fn span_value(data: &[u8], sp: FieldSpan, opts: Options) -> Vec<u8> {
    let mut out = Vec::<u8>::with_capacity(if sp.end >= sp.start {
        sp.end - sp.start + 16
    } else {
        16
    });
    if sp.quoting == Quoting::Escaped {
        unescape_into(data, &opts, sp.start, sp.end, &mut out);
    } else {
        out.extend_from_slice(sp.slice(data));
    }
    out
}

pub fn rewrite_bytes(data: &[u8], opts: Options) -> Result<Vec<u8>> {
    let mut spans: Vec<FieldSpan> = vec![];
    let mut out = Vec::<u8>::with_capacity(data.len() + 16);
    let mut at = 0;
    let mut line = 1;
    while let Some(row) = parse_row(data, at, &opts, line, &mut spans)? {
        write_row(&mut out, data, &spans, &opts);
        at = row.next;
        line = row.line;
    }
    Ok(out)
}

pub fn first_row(data: &[u8], opts: Options, spans: &mut Vec<FieldSpan>) -> Result<Row> {
    Ok(match parse_row(data, 0, &opts, 1, spans)? {
        Some(row) => row,
        None => Row {
            next: 0,
            fields: 0,
            line: 0,
        },
    })
}

pub fn parse_all_fields(data: &[u8], opts: Options) -> Result<(Vec<Vec<Vec<u8>>>, usize)> {
    let mut rows: Vec<Vec<Vec<u8>>> = vec![];
    let mut spans: Vec<FieldSpan> = vec![];
    let mut at = 0;
    let mut line = 1;
    while let Some(row) = parse_row(data, at, &opts, line, &mut spans)? {
        let mut fields = Vec::with_capacity(spans.len());
        for sp in spans.iter().copied() {
            fields.push(span_value(data, sp, opts).to_vec());
        }
        rows.push(fields);
        at = row.next;
        line = row.line;
    }
    Ok((rows, line))
}

pub fn format_rows_bytes(rows: &[Vec<Vec<u8>>], opts: Options) -> Vec<u8> {
    let mut out = Vec::<u8>::with_capacity(128);
    for r in 0..rows.len() {
        let n = rows[r].len();
        if n == 1 && rows[r][0].is_empty() {
            out.push(opts.quote);
            out.push(opts.quote);
            out.push(b'\n');
            continue;
        }
        for c in 0..n {
            if c > 0 {
                out.push(opts.delimiter);
            }
            write_field(&mut out, &rows[r][c], &opts);
        }
        out.push(b'\n');
    }
    out
}

pub fn parse_all_error(data: &[u8], opts: Options) -> Option<Error> {
    let mut spans: Vec<FieldSpan> = vec![];
    let mut at = 0;
    let mut line = 1;
    (|| -> Result<()> {
        while let Some(row) = parse_row(data, at, &opts, line, &mut spans)? {
            at = row.next;
            line = row.line;
        }
        Ok(())
    })()
    .err()
}

pub fn cursor_all_error(data: &[u8], opts: Options) -> Option<Error> {
    let mut cur = Cursor::new(0, 1);
    let mut spans: Vec<FieldSpan> = vec![];
    (|| -> Result<()> {
        while cur.next_row(data, &opts, &mut spans)?.is_some() {}
        Ok(())
    })()
    .err()
}

pub fn row_error_at(data: &[u8], at: usize, line: usize, o: Options) -> Option<Error> {
    let mut spans: Vec<FieldSpan> = vec![];
    parse_row(data, at, &o, line, &mut spans).err()
}

pub fn record_error_at(data: &[u8], at: usize, line: usize, o: Options) -> Option<Error> {
    let mut rec = OwnedRecord::new();
    parse_record(data, at, &o, line, &mut rec).err()
}

pub fn cursor_error(c: &mut Cursor, data: &[u8], o: Options) -> Option<Error> {
    let mut spans: Vec<FieldSpan> = vec![];
    c.next_row(data, &o, &mut spans).err()
}

pub fn scan_row_error(c: &mut Cursor, data: &[u8], o: Options) -> Option<Error> {
    let mut s = NoopSink {};
    c.scan_row(data, &o, &mut s).err()
}

pub fn scan_all_error(data: &[u8], o: Options) -> Option<Error> {
    let mut s = NoopSink {};
    scan_all(data, &o, &mut s).err()
}

pub fn count_rows_error(data: &[u8], o: Options) -> Option<Error> {
    count_rows(data, &o).err()
}

pub fn count_prefix_error(
    data: &[u8],
    at: usize,
    line: usize,
    o: Options,
    end: PrefixEnd,
) -> Option<Error> {
    count_rows_prefix(data, at, line, &o, matches!(end, PrefixEnd::Eof)).err()
}

pub fn ref_digest(data: &[u8], opts: Options) -> Result<DigestSink> {
    let mut sink = DigestSink::new(FieldDecode::Unescape);
    let mut cur = Cursor::new(0, 1);
    let mut spans: Vec<FieldSpan> = vec![];
    let mut prev_next = 0;
    let mut exp_line = 1;
    while let Some(row) = cur.next_row(data, &opts, &mut spans)? {
        exp_line += count_newlines(data, prev_next, row.next);
        prev_next = row.next;
        if opts.track_lines {
            if row.line != exp_line {
                sink.bad_line += 1;
            }
        } else if row.line != 0 {
            sink.bad_line += 1;
        }
        for sp in spans.iter().copied() {
            let u = if sp.quoting == Quoting::Escaped {
                ref_unescape(data, opts.quote, sp.start, sp.end)
            } else {
                span_value(data, sp, opts)
            };
            sink.on_field(&u, &opts, sp)
        }
        FieldSink::on_row(&mut sink, row)
    }
    Ok(sink)
}

pub fn assert_cursor_eq_parse(data: &[u8], opts: Options) -> Result<()> {
    let mut sp_a: Vec<FieldSpan> = vec![];
    let mut sp_b: Vec<FieldSpan> = vec![];
    let mut at = 0;
    let mut line = 1;
    let mut cur = Cursor::new(0, 1);
    let mut nrows = 0;
    loop {
        match (
            parse_row(data, at, &opts, line, &mut sp_a)?,
            cur.next_row(data, &opts, &mut sp_b)?,
        ) {
            (None, None) => {
                assert_eq!(cur.at, at);
                assert_eq!(cur.line, line);
                break;
            }
            (Some(a), Some(b)) => {
                assert_eq!(a, b);
                assert_eq!(cur.at, b.next);
                assert_eq!(cur.line, b.line);
                assert_eq!(sp_a, sp_b);
                if opts.track_lines {
                    assert!(b.line >= line);
                } else {
                    assert_eq!(b.line, 0);
                }
                at = a.next;
                line = a.line;
                nrows += 1;
            }
            _ => {
                panic!("not reached");
            }
        }
    }
    assert_eq!(count_rows(data, &opts)?, nrows);
    Ok(())
}

pub fn assert_owned_eq_borrowed(data: &[u8], opts: Options) -> Result<()> {
    let mut cs = Cursor::new(0, 1);
    let mut co = Cursor::new(0, 1);
    let mut spans: Vec<FieldSpan> = vec![];
    let mut rec = OwnedRecord::new();
    let mut rows = 0;
    loop {
        match (
            cs.next_row(data, &opts, &mut spans)?,
            co.next_record(data, &opts, &mut rec)?,
        ) {
            (None, None) => break,
            (Some(ra), Some(rb)) => {
                rows += 1;
                assert_eq!(ra, rb);
                assert_eq!(spans.len(), rec.len());
                assert_eq!(rec.is_empty(), (spans.is_empty()));
                let mut total = 0;
                for i in 0..spans.len() {
                    let want = span_value(data, spans[i], opts);
                    total += want.len();
                    assert_eq!(rec.field(i), &want);
                }
                assert_eq!(rec.byte_len(), total);
            }
            _ => {
                panic!("not reached");
            }
        }
    }
    let mut row_out = Vec::<u8>::with_capacity(data.len() + 32);
    let mut row_meta: Vec<usize> = vec![];
    let mut rec_out = Vec::<u8>::with_capacity(data.len() + 32);
    let mut rec_meta: Vec<usize> = vec![];
    let mut row_n = 0;
    let mut rec_n = 0;
    for_each_row(data, &opts, |row, fields| {
        row_n += 1;
        row_meta.push(row.next);
        row_meta.push(row.fields);
        row_meta.push(row.line);
        row_meta.push(fields.len());
        for sp in fields.iter().copied() {
            let v = span_value(data, sp, opts);
            row_meta.push(v.len());
            row_out.extend_from_slice(&v);
        }
        Ok(())
    })?;
    for_each_record(data, &opts, |row, r| {
        rec_n += 1;
        rec_meta.push(row.next);
        rec_meta.push(row.fields);
        rec_meta.push(row.line);
        rec_meta.push(r.len());
        for i in 0..r.len() {
            let f = r.field(i);
            rec_meta.push(f.len());
            rec_out.extend_from_slice(f);
        }
        Ok(())
    })?;
    assert_eq!(row_n, rows);
    assert_eq!(rec_n, rows);
    assert_eq!(row_meta, rec_meta);
    assert_eq!(&row_out, &rec_out);
    Ok(())
}

pub fn assert_raw_cursor_eq_scan(data: &[u8], opts: Options) -> Result<DigestSink> {
    let mut raw_cur = DigestSink::new(FieldDecode::Raw);
    let mut cur = Cursor::new(0, 1);
    let mut rcount = 0;
    while cur.scan_row(data, &opts, &mut raw_cur)?.is_some() {
        rcount += 1;
    }
    let mut raw_all = DigestSink::new(FieldDecode::Raw);
    let st = scan_all(data, &opts, &mut raw_all)?;
    assert_eq!(rcount, raw_cur.rows);
    assert_eq!(raw_cur.bad_line, 0);
    assert_eq!(raw_all.bad_len, 0);
    assert_eq!(raw_all, raw_cur);
    assert_eq!(st.rows, raw_cur.rows);
    assert_eq!(st.fields, raw_cur.fields);
    if opts.track_lines {
        assert_eq!(st.line, cur.line);
    }
    Ok(raw_all)
}

pub fn check_all_entry_parity(data: &[u8], opts: Options) -> Result<DigestSink> {
    assert_cursor_eq_parse(data, opts)?;
    let oracle = ref_digest(data, opts)?;
    assert_eq!(oracle.bad_len, 0);
    assert_eq!(oracle.bad_line, 0);
    let mut ds_cur = DigestSink::new(FieldDecode::Unescape);
    let mut cur = Cursor::new(0, 1);
    let mut cur_prev_line = if opts.track_lines { 1 } else { 0 };
    let mut cur_rows = 0;
    while let Some(row) = cur.scan_row(data, &opts, &mut ds_cur)? {
        cur_rows += 1;
        assert_eq!(row.line, cur.line);
        if opts.track_lines {
            assert!(row.line >= cur_prev_line);
            cur_prev_line = row.line;
        } else {
            assert_eq!(row.line, 0);
        }
    }
    assert_eq!(cur_rows, oracle.rows);
    let mut ds_scan = DigestSink::new(FieldDecode::Unescape);
    let st_s = scan_all(data, &opts, &mut ds_scan)?;
    let (st_f, ds_fold) = fold_all(data, &opts, DigestSink::new(FieldDecode::Unescape))?;
    let mut rs_s = row_digest_sink();
    let st_rs = scan_rows(data, &opts, &mut rs_s)?;
    let (st_fr, rs_f) = fold_rows(data, &opts, row_digest_sink())?;
    let mut fe = row_digest_sink();
    for_each_row(data, &opts, |row, fields| {
        let _: () = RowSink::on_row(&mut fe, data, &opts, row, fields);
        Ok(())
    })?;
    assert_eq!(ds_cur, oracle);
    assert_eq!(ds_scan, oracle);
    assert_eq!(ds_fold, oracle);
    assert_eq!(rs_s.inner, oracle);
    assert_eq!(rs_f.inner, oracle);
    assert_eq!(fe.inner, oracle);
    assert_eq!(st_s, st_f);
    assert_eq!(st_s, st_rs);
    assert_eq!(st_s, st_fr);
    assert_eq!(st_s.rows, oracle.rows);
    assert_eq!(st_s.fields, oracle.fields);
    let pre = count_rows_prefix(data, 0, 1, &opts, false)?;
    let end = count_rows_prefix(data, pre.consumed, pre.line, &opts, true)?;
    assert_eq!(pre.rows + end.rows, oracle.rows);
    assert_eq!(end.consumed, data.len());
    if opts.track_lines {
        assert_eq!(st_s.line, cur.line);
        assert_eq!(end.line, cur.line);
        if oracle.rows > 0 {
            assert_eq!(oracle.last_line, cur.line);
        }
    } else {
        assert_eq!(st_s.line, 0);
        assert_eq!(oracle.max_line, 0);
        assert_eq!(oracle.last_line, 0);
    }
    Ok(oracle)
}

pub fn assert_all_entry_parity(data: &[u8], opts: Options) -> Result<()> {
    let _ = check_all_entry_parity(data, opts)?;
    Ok(())
}

pub fn assert_eager_lazy_parity(data: &[u8], opts: Options) -> Result<()> {
    let eager = check_all_entry_parity(data, with_lines(opts, LineTrack::On))?;
    let lazy = check_all_entry_parity(data, with_lines(opts, LineTrack::Off))?;
    assert_eq!(lazy.rows, eager.rows);
    assert_eq!(lazy.fields, eager.fields);
    assert_eq!(lazy.bytes, eager.bytes);
    assert_eq!(lazy.plain, eager.plain);
    assert_eq!(lazy.quoted, eager.quoted);
    assert_eq!(lazy.escaped, eager.escaped);
    assert_eq!(lazy.hash, eager.hash);
    Ok(())
}

pub fn assert_all_hostile_agree(data: &[u8], opts: Options) {
    let want_err = scan_all_error(data, with_lines(opts, LineTrack::On));
    let mut cur = Cursor::new(0, 1);
    let mut spans: Vec<FieldSpan> = vec![];
    let mut cr = ScanStats {
        rows: 0,
        fields: 0,
        line: if opts.track_lines { 1 } else { 0 },
    };
    let c_err: Option<Error> = (|| -> Result<()> {
        while let Some(r) = cur.next_row(data, &opts, &mut spans)? {
            cr.rows += 1;
            cr.fields += r.fields;
            cr.line = r.line;
        }
        Ok(())
    })()
    .err();
    let z = ScanStats {
        rows: 0,
        fields: 0,
        line: 0,
    };
    let mut s_st = z;
    let mut f_st = z;
    let mut sr_st = z;
    let mut fe_rows = 0;
    let mut cnt_rows = 0;
    let mut pfx = CountResult {
        consumed: 0,
        rows: 0,
        line: 1,
    };
    let s_err: Option<Error> = (|| -> Result<()> {
        let mut n = NoopSink {};
        s_st = scan_all(data, &opts, &mut n)?;
        Ok(())
    })()
    .err();
    let f_err: Option<Error> = (|| -> Result<()> {
        let (st, _) = fold_all(data, &opts, NoopSink {})?;
        f_st = st;
        Ok(())
    })()
    .err();
    let sr_err: Option<Error> = (|| -> Result<()> {
        let mut rs = row_digest_sink();
        sr_st = scan_rows(data, &opts, &mut rs)?;
        Ok(())
    })()
    .err();
    let fe_err: Option<Error> = (|| -> Result<()> {
        for_each_row(data, &opts, |_r, _fs| {
            fe_rows += 1;
            Ok(())
        })?;
        Ok(())
    })()
    .err();
    let cnt_err: Option<Error> = (|| -> Result<()> {
        cnt_rows = count_rows(data, &opts)?;
        Ok(())
    })()
    .err();
    let pfx_err: Option<Error> = (|| -> Result<()> {
        pfx = count_rows_prefix(data, 0, 1, &opts, true)?;
        Ok(())
    })()
    .err();
    assert!(
        c_err == want_err,
        "next_row error mismatch len={} strict={}",
        data.len(),
        opts.strict_quotes
    );
    assert!(
        s_err == want_err,
        "scan_all error mismatch len={} strict={}",
        data.len(),
        opts.strict_quotes
    );
    assert!(
        f_err == want_err,
        "fold_all error mismatch len={} strict={}",
        data.len(),
        opts.strict_quotes
    );
    assert!(
        sr_err == want_err,
        "scan_rows error mismatch len={} strict={}",
        data.len(),
        opts.strict_quotes
    );
    assert!(
        fe_err == want_err,
        "for_each_row error mismatch len={} strict={}",
        data.len(),
        opts.strict_quotes
    );
    assert!(
        cnt_err == want_err,
        "count_rows error mismatch len={} strict={}",
        data.len(),
        opts.strict_quotes
    );
    assert!(
        pfx_err == want_err,
        "count_rows_prefix error mismatch len={} strict={}",
        data.len(),
        opts.strict_quotes
    );
    if want_err.is_none() {
        assert_eq!(cr, s_st);
        assert_eq!(cr, f_st);
        assert_eq!(cr, sr_st);
        assert_eq!(cr.rows, fe_rows);
        assert_eq!(cr.rows, cnt_rows);
        assert_eq!(cr.rows, pfx.rows);
        if opts.track_lines {
            assert_eq!(cr.line, pfx.line);
        }
    }
}

pub fn assert_counters_match_scan(data: &[u8], o: Options) {
    let want = scan_all_error(data, with_lines(o, LineTrack::On));
    assert!(want.is_some());
    assert_eq!(count_rows_error(data, o), want);
    assert_eq!(count_prefix_error(data, 0, 1, o, PrefixEnd::Eof), want);
}

pub fn parse_chunked_manual(
    data: &[u8],
    chunk_sz: usize,
    opts: Options,
) -> Result<(Vec<Vec<Vec<u8>>>, usize)> {
    let mut rows: Vec<Vec<Vec<u8>>> = vec![];
    let mut spans: Vec<FieldSpan> = vec![];
    let mut buf = Vec::<u8>::with_capacity(64);
    let mut tail = Vec::<u8>::with_capacity(64);
    let mut pos = 0;
    let mut line = 1;
    loop {
        if pos < data.len() {
            let take = (data.len() - pos).min(chunk_sz);
            buf.extend_from_slice(&data[pos..pos + take]);
            pos += take;
        }
        let at_eof = pos >= data.len();
        let mut at = 0;
        {
            let v = &buf;
            while at < v.len() {
                let maybe = match parse_row(v, at, &opts, line, &mut spans) {
                    Ok(x) => x,
                    Err(Error {
                        problem: Problem::UnclosedQuote,
                        line: el,
                        offset: eo,
                        ..
                    }) => {
                        if !at_eof {
                            break;
                        }
                        return Err(fault(Problem::UnclosedQuote, el, eo));
                    }
                    Err(err) => return Err(err),
                };
                let Some(row) = maybe else {
                    break;
                };
                if !at_eof && row.next == v.len() {
                    break;
                }
                let mut fields = Vec::with_capacity(spans.len());
                for sp in spans.iter().copied() {
                    fields.push(span_value(v, sp, opts).to_vec());
                }
                rows.push(fields);
                at = row.next;
                line = row.line;
            }
            tail.clear();
            if at < v.len() {
                tail.extend_from_slice(&v[at..v.len()]);
            }
        }
        buf.clear();
        buf.extend_from_slice(&tail);
        if at_eof {
            break;
        }
    }
    Ok((rows, line))
}

pub fn drop_mask_of(field: &[u8], qch: u8) -> u64 {
    let mut mask = 0;
    let mut i = 0;
    while i < field.len() {
        if field[i] == qch && i + 1 < field.len() && field[i + 1] == qch {
            mask |= 1 << (i + 1);
            i += 2;
        } else {
            i += 1;
        }
    }
    mask
}

pub fn make_unesc_field(len: usize, kind: UnescField, qch: u8) -> Vec<u8> {
    let mut out = Vec::<u8>::with_capacity(len);
    let mid = (len / 4) * 2;
    for i in 0..len {
        out.push((97 + (i % 20)) as u8);
    }
    match kind {
        UnescField::EndsAndMidEven => {
            if len >= 8 {
                out[0] = qch;
                out[1] = qch;
                out[mid] = qch;
                out[mid + 1] = qch;
                out[len - 2] = qch;
                out[len - 1] = qch
            }
        }
        UnescField::EndsAndMidOdd => {
            if len >= 2 {
                out[0] = qch;
                out[1] = qch;
                out[len - 2] = qch;
                out[len - 1] = qch
            }
            if len >= 10 {
                out[len / 2 - 1] = qch;
                out[len / 2] = qch
            }
        }
        UnescField::AllPairsLead => {
            for i in 0..(len / 2) * 2 {
                out[i] = qch;
            }
            if (len % 2) == 1 {
                out[len - 1] = b'z'
            }
        }
        UnescField::AllPairsTrail => {
            for i in 0..len {
                out[i] = if (len % 2) == 1 && i == 0 { b'z' } else { qch };
            }
        }
        UnescField::EndPair => {
            if len >= 2 {
                out[len - 2] = qch;
                out[len - 1] = qch
            }
        }
        UnescField::Clean => (),
        UnescField::LoneAt0And2 => {
            if len >= 1 {
                out[0] = qch;
            }
            if len >= 3 {
                out[2] = qch;
            }
        }
        UnescField::EndTriple => {
            if len >= 3 {
                out[len - 3] = qch;
                out[len - 2] = qch;
                out[len - 1] = qch
            } else if len >= 1 {
                out[len - 1] = qch
            }
        }
        UnescField::AllQuotes => {
            for i in 0..len {
                out[i] = qch;
            }
        }
    }
    out
}

pub fn pad_unescape(field: &[u8], prefix: usize, tail: usize, tail_q: u8) -> Vec<u8> {
    let mut data = Vec::<u8>::with_capacity(prefix + field.len() + tail);
    push_rep(&mut data, 0x5A, prefix);
    data.extend_from_slice(field);
    for k in 0..tail {
        data.push(if k == 0 && tail_q != 0 {
            tail_q
        } else {
            (0xA0 + (k % 31)) as u8
        });
    }
    data
}

pub fn check_drop64(field: &[u8], prefix: usize, avail: usize, sc_len: usize) {
    let data = pad_unescape(field, prefix, avail - field.len(), 0);
    let mut sc = Vec::<u8>::new();
    push_rep(&mut sc, 0xCD, sc_len);
    let sl = &mut sc[0..sc_len];
    let n = unescape_drop64(
        &data,
        b'"',
        prefix,
        prefix + field.len(),
        drop_mask_of(field, b'"'),
        sl,
    );
    assert_eq!(&sl[0..n], &ref_unescape(field, b'"', 0, field.len()));
}

pub fn check_straddle(field: &[u8], prefix: usize, tail: usize, sc_len: usize) {
    let data = pad_unescape(field, prefix, tail, 0);
    let mut sc = Vec::<u8>::new();
    push_rep(&mut sc, 0xCD, sc_len);
    let sl = &mut sc[0..sc_len];
    let n = unescape_straddle(&data, b'"', prefix, prefix + field.len(), sl);
    assert_eq!(&sl[0..n], &ref_unescape(field, b'"', 0, field.len()));
}

pub fn check_parity_rejected(field: &[u8]) {
    let data = pad_unescape(field, 11, 128 - field.len(), 0);
    let mut sc = Vec::<u8>::new();
    push_rep(&mut sc, 0xCD, 4112);
    let sl = &mut sc[0..4112];
    assert_eq!(unescape_short_pairs(&data, b'"', 11, field.len(), sl), None);
    let n = unescape_straddle(&data, b'"', 11, 11 + field.len(), sl);
    assert_eq!(&sl[0..n], &ref_unescape(field, b'"', 0, field.len()));
}

pub const ERR_SHOW_CASES: [(Error, &str, &str); 5] = [
    (fault(Problem::UnclosedQuote, 1, 3), "UnclosedQuote", "3"),
    (fault(Problem::BareQuote, 2, 8), "BareQuote", "8"),
    (
        fault(Problem::TrailingAfterQuote, 3, 11),
        "TrailingAfterQuote",
        "11",
    ),
    (fault(Problem::FieldTooLarge, 4, 15), "FieldTooLarge", "15"),
    (fault(Problem::TooManyFields, 5, 19), "TooManyFields", "19"),
];

pub const FMT_CASES: [(&str, &[u8], usize, &[u8]); 27] = [
    ("empty", b"", 0, b""),
    ("blank_lf", b"\n", 1, b"\n"),
    ("blank_crlf", b"\r\n", 1, b"\n"),
    ("plain", b"a,b,c\n", 1, b"a,b,c\n"),
    ("trailing_comma", b"a,b,\n", 1, b"a,b,\n"),
    ("double_comma", b",,\n", 1, b",,\n"),
    ("single_comma", b",\n", 1, b",\n"),
    ("crlf_rows", b"a,b\r\nc,d\r\n", 2, b"a,b\nc,d\n"),
    ("bare_cr_rows", b"a\rb\r", 2, b"a\nb\n"),
    ("crlf_no_final_nl", b"a\r\nb", 2, b"a\nb\n"),
    ("quoted_delim", b"\"a,b\",c\n", 1, b"\"a,b\",c\n"),
    ("quoted_lf", b"\"a\nb\",c\n", 1, b"\"a\nb\",c\n"),
    ("quoted_crlf", b"\"a\r\nb\",c\n", 1, b"\"a\r\nb\",c\n"),
    (
        "quoted_lf_two",
        b"\"a\nb\",c\nd,e\n",
        2,
        b"\"a\nb\",c\nd,e\n",
    ),
    ("doubled_quote", b"\"a\"\"b\",c\n", 1, b"\"a\"\"b\",c\n"),
    ("four_quotes", b"\"\"\"\"", 1, b"\"\"\"\"\n"),
    ("single_empty_q_nl", b"\"\"\n", 1, b"\"\"\n"),
    ("single_empty_q", b"\"\"", 1, b"\"\"\n"),
    (
        "blank_and_empty_q",
        b"\n\"\"\n\n\"\"\r\n",
        4,
        b"\n\"\"\n\n\"\"\n",
    ),
    ("lenient_bare_q", b"a\"b\n", 1, b"\"a\"\"b\"\n"),
    (
        "punct_escapes",
        b"1,hello,\"a,b\",\"say \"\"hi\"\"\",\"x\ny\"\n2,,,\"\"\"\",\n",
        2,
        b"1,hello,\"a,b\",\"say \"\"hi\"\"\",\"x\ny\"\n2,,,\"\"\"\",\n",
    ),
    ("no_final_nl", b"a,b", 1, b"a,b\n"),
    ("no_final_nl_two", b"a,b\nc", 2, b"a,b\nc\n"),
    ("keep_empty_cols", b"a,b,,d,", 1, b"a,b,,d,\n"),
    (
        "edge_commas_quoted",
        b"\",head\",mid,\"tail,\"",
        1,
        b"\",head\",mid,\"tail,\"\n",
    ),
    ("edge_esc_comma", b"\"a\"\"b,c\"", 1, b"\"a\"\"b,c\"\n"),
    ("three_blanks", b"\n\n\n", 3, b"\n\n\n"),
];

pub const OK_CAP_CASES: [(&str, &[u8], Options); 19] = [
    ("cap3_abc", b"abc", CAP3),
    ("cap3_qabc", b"\"abc\"", CAP3),
    ("cols2_ab", b"a,b", COLS2),
    ("cap0_qq", b"\"\"", CAP0),
    ("cap0_commas", b",,", CAP0),
    ("cap3_esc_fit", b"\"a\"\"\"", CAP3),
    ("huge_caps", b"hello,\"world\"", HUGE_CAPS),
    ("cols0_empty", b"", COLS0),
    ("cols0_nl", b"\n", COLS0),
    ("cols1_a", b"a", COLS1),
    ("cap3_cr_fit", b"\"ab\r\"", CAP3),
    ("cap4_lenient_fit", b"\"a\"x", CAP4),
    ("loose_trail1", b"\"a\"x", Options { ..Options::RFC4180 }),
    (
        "loose_trail2",
        b"a,\"b\" c\n",
        Options { ..Options::RFC4180 },
    ),
    (
        "loose_trail3",
        b"\"ab\"cd,x\"y\n",
        Options { ..Options::RFC4180 },
    ),
    ("loose_bare", b"a\"b", Options { ..Options::RFC4180 }),
    (
        "loose_cr_trail",
        b"\"a\r\"x",
        Options { ..Options::RFC4180 },
    ),
    (
        "loose_64_nl",
        b"a,\"b,c\"x,d,e,f,g,h,i,j,k,l,m,n,o,p\nq,r,s,t,u,v,w,x,y,z,0,1,2,3,4,5,6,7,8\n",
        Options { ..Options::RFC4180 },
    ),
    (
        "loose_64_nonl",
        b"a,\"b,c\"x,d,e,f,g,h,i,j,k,l,m,n,o,p,q,r,s,t,u,v,w,x,y,z,01234567890123456789,end\n",
        Options { ..Options::RFC4180 },
    ),
];

pub const ERR_CASES: [(&str, &[u8], Options, Error); 54] = [
    (
        "unclosed_start",
        b"\"abc",
        Options { ..Options::RFC4180 },
        fault(Problem::UnclosedQuote, 1, 1),
    ),
    (
        "unclosed_col2",
        b"a,\"b",
        LAZY,
        fault(Problem::UnclosedQuote, 1, 3),
    ),
    (
        "unclosed_nl",
        b"\"a\nb",
        Options { ..Options::RFC4180 },
        fault(Problem::UnclosedQuote, 1, 1),
    ),
    (
        "unclosed_after_ml",
        b"\"x\ny\",b\nc,\"open",
        Options { ..Options::RFC4180 },
        fault(Problem::UnclosedQuote, 3, 11),
    ),
    (
        "unclosed_line3",
        b"a,b\nc,d\ne,\"open",
        Options { ..Options::RFC4180 },
        fault(Problem::UnclosedQuote, 3, 11),
    ),
    (
        "unclosed_short_10",
        b"h1,h2\nok,\"open\nline3\nline4\n",
        Options { ..Options::RFC4180 },
        fault(Problem::UnclosedQuote, 2, 10),
    ),
    (
        "unclosed_2_7",
        b"a,b\nc,\"d",
        LAZY,
        fault(Problem::UnclosedQuote, 2, 7),
    ),
    (
        "trail_short",
        b"\"a\"x",
        STRICT,
        fault(Problem::TrailingAfterQuote, 1, 4),
    ),
    (
        "trail_space",
        b"a,\"b\" c\n",
        STRICT,
        fault(Problem::TrailingAfterQuote, 1, 6),
    ),
    (
        "trail_cd",
        b"\"ab\"cd",
        STRICT,
        fault(Problem::TrailingAfterQuote, 1, 5),
    ),
    (
        "trail_line4",
        b"a\nb\nc\n\"a\"x",
        STRICT,
        fault(Problem::TrailingAfterQuote, 4, 10),
    ),
    (
        "trail_after_cr",
        b"\"a\r\"x",
        STRICT,
        fault(Problem::TrailingAfterQuote, 2, 5),
    ),
    (
        "trail_line3",
        b"r1\nr2\n\"ab\"cd\n",
        STRICT,
        fault(Problem::TrailingAfterQuote, 3, 11),
    ),
    (
        "trail_64_nl",
        b"a,\"b,c\"x,d,e,f,g,h,i,j,k,l,m,n,o,p\nq,r,s,t,u,v,w,x,y,z,0,1,2,3,4,5,6,7,8\n",
        STRICT,
        fault(Problem::TrailingAfterQuote, 1, 8),
    ),
    (
        "trail_64_nonl",
        b"a,\"b,c\"x,d,e,f,g,h,i,j,k,l,m,n,o,p,q,r,s,t,u,v,w,x,y,z,01234567890123456789,end\n",
        STRICT,
        fault(Problem::TrailingAfterQuote, 1, 8),
    ),
    ("bare_xy", b"x\"y", STRICT, fault(Problem::BareQuote, 1, 2)),
    ("bare_ab", b"a\"b", STRICT, fault(Problem::BareQuote, 1, 2)),
    (
        "bare_line4",
        b"a\nb\nc\nx\"y",
        STRICT,
        fault(Problem::BareQuote, 4, 8),
    ),
    (
        "bare_line3",
        b"r1\nr2\nx\"y\n",
        STRICT,
        fault(Problem::BareQuote, 3, 8),
    ),
    (
        "bare_64",
        b"a,b,c,d\"e,f,g,h,i,j,k,l,m,n,o,p,q,r,s,t,u,v,w,x,y,z,0,1,2,3,4,5,6,7,8,9\n",
        STRICT,
        fault(Problem::BareQuote, 1, 8),
    ),
    (
        "cap3_plain",
        b"abcd",
        CAP3,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap3_quoted",
        b"\"abcd\"",
        CAP3,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap3_esc_over",
        b"\"ab\"\"\"",
        CAP3,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap3_esc_d",
        b"\"abc\"\"d\"",
        CAP3,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap3_unclosed_over",
        b"\"abcd",
        CAP3,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap3_unclosed_eq",
        b"\"abc",
        CAP3,
        fault(Problem::UnclosedQuote, 1, 1),
    ),
    (
        "cap3_esc_unclosed",
        b"\"a\"\"",
        CAP3,
        fault(Problem::UnclosedQuote, 1, 1),
    ),
    (
        "cap3_crlf_over",
        b"\"ab\r\n\"",
        CAP3,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap3_cr_unclosed",
        b"\"ab\r",
        CAP3,
        fault(Problem::UnclosedQuote, 1, 1),
    ),
    (
        "cap3_cr_line2",
        b"x\r\"ab\r",
        CAP3,
        fault(Problem::UnclosedQuote, 2, 3),
    ),
    (
        "cap2_crlf_over",
        b"\"ab\r\n\"",
        CAP2,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap0_plain",
        b"a",
        CAP0,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap0_quoted",
        b"\"a\"",
        CAP0,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap0_unclosed_a",
        b"\"a",
        CAP0,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap0_lone_q",
        b"\"",
        CAP0,
        fault(Problem::UnclosedQuote, 1, 1),
    ),
    (
        "cap0_triple_q",
        b"\"\"\"",
        CAP0,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap4_lenient_trail",
        b"\"ab\"cd",
        CAP4,
        fault(Problem::FieldTooLarge, 1, 1),
    ),
    (
        "cap4_closed_q",
        b"ab,\"12345\"",
        CAP4,
        fault(Problem::FieldTooLarge, 1, 4),
    ),
    (
        "cap4_unclosed_q",
        b"ab,\"12345",
        CAP4,
        fault(Problem::FieldTooLarge, 1, 4),
    ),
    (
        "cap4_unclosed_eq",
        b"ab,\"1234",
        CAP4,
        fault(Problem::UnclosedQuote, 1, 4),
    ),
    (
        "cap4_plain",
        b"ab,12345",
        CAP4,
        fault(Problem::FieldTooLarge, 1, 4),
    ),
    (
        "cols2",
        b"a,b,c",
        COLS2,
        fault(Problem::TooManyFields, 1, 5),
    ),
    ("cols0_a", b"a", COLS0, fault(Problem::TooManyFields, 1, 1)),
    (
        "cols1_trail",
        b"a,",
        COLS1,
        fault(Problem::TooManyFields, 1, 3),
    ),
    (
        "short_u1",
        b"a,\"unclosed",
        LAZY,
        fault(Problem::UnclosedQuote, 1, 3),
    ),
    (
        "short_u2",
        b"a,b\nc,\"still_open",
        LAZY,
        fault(Problem::UnclosedQuote, 2, 7),
    ),
    (
        "short_b1",
        b"a,b\"c",
        STRICT_LAZY,
        fault(Problem::BareQuote, 1, 4),
    ),
    (
        "short_b2",
        b"x,y\nz,w\"q",
        STRICT_LAZY,
        fault(Problem::BareQuote, 2, 8),
    ),
    (
        "short_t1",
        b"a,\"b\"c",
        STRICT_LAZY,
        fault(Problem::TrailingAfterQuote, 1, 6),
    ),
    (
        "short_t2",
        b"x,y\nz,\"q\"junk",
        STRICT_LAZY,
        fault(Problem::TrailingAfterQuote, 2, 10),
    ),
    (
        "short_f1",
        b"a,bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        CAP20_LAZY,
        fault(Problem::FieldTooLarge, 1, 3),
    ),
    (
        "short_f2",
        b"x,y\nz,cccccccccccccccccccccccccccccc",
        CAP20_LAZY,
        fault(Problem::FieldTooLarge, 2, 7),
    ),
    (
        "short_c1",
        b"a,b,c,d",
        COLS3_LAZY,
        fault(Problem::TooManyFields, 1, 7),
    ),
    (
        "short_c2",
        b"x,y\nz,a,b,c,d",
        COLS3_LAZY,
        fault(Problem::TooManyFields, 2, 11),
    ),
];

pub const CLAMP_SPANS: [FieldSpan; 4] = [
    FieldSpan {
        start: 8,
        end: 3,
        quoting: Quoting::Plain,
    },
    FieldSpan {
        start: 7,
        end: 3,
        quoting: Quoting::Plain,
    },
    FieldSpan {
        start: 0,
        end: 999,
        quoting: Quoting::Quoted,
    },
    FieldSpan {
        start: 500,
        end: 600,
        quoting: Quoting::Escaped,
    },
];

// Focused contract and table tests
#[test]
fn options_defaults_match_rfc4180_and_tsv_in_const() -> Result<()> {
    const {
        let (o, t) = (Options::RFC4180, Options::TSV);
        assert!(o.delimiter == b',' && t.delimiter == b'\t');
        assert!(o.quote == b'"' && t.quote == b'"');
        assert!(!o.strict_quotes && !t.strict_quotes && o.track_lines && t.track_lines);
        assert!(o.max_field_bytes == 16_777_216 && o.max_fields_per_row == 65_536);
        assert!(t.max_field_bytes == 16_777_216 && t.max_fields_per_row == 65_536);
    }
    assert_eq!(Options::default(), Options::RFC4180);
    Ok(())
}

#[test]
fn error_shifted_preserves_variants_and_offsets_in_const() -> Result<()> {
    for (problem, line, offset, delta, moved) in [
        (Problem::UnclosedQuote, 1, 2, 0, 2),
        (Problem::UnclosedQuote, 1, 2, 10, 12),
        (Problem::BareQuote, 2, 3, 5, 8),
        (Problem::TrailingAfterQuote, 3, 4, 6, 10),
        (Problem::FieldTooLarge, 4, 5, 7, 12),
        (Problem::TooManyFields, 5, 6, 8, 14),
    ] {
        assert_eq!(
            fault(problem, line, offset).shifted(delta),
            fault(problem, line, moved)
        );
    }
    const {
        assert!(fault(Problem::BareQuote, 2, 3).shifted(5).offset == 8);
    }

    Ok(())
}

#[test]
fn bom_len_detects_only_complete_utf_8_bom_prefixes() -> Result<()> {
    assert_eq!(bom_len(b""), 0);
    assert_eq!(bom_len(b"a,b\n"), 0);
    assert_eq!(bom_len(b"\xef"), 0);
    assert_eq!(bom_len(b"\xef\xbb"), 0);
    assert_eq!(bom_len(b"\xef\xbb\xbe"), 0);
    assert_eq!(bom_len(b"\xef\xbb\xbfa,b\n"), 3);
    let only_bom: &[u8] = b"\xef\xbb\xbf";
    let mut spans: Vec<FieldSpan> = vec![];
    assert_eq!(bom_len(only_bom), 3);
    assert!(parse_row(only_bom, 3, &Options::RFC4180, 1, &mut spans)?.is_none());
    let bom_q: &[u8] = b"\xef\xbb\xbf\"a\",b";
    let Some(r) = parse_row(bom_q, bom_len(bom_q), &Options::RFC4180, 1, &mut spans)? else {
        panic!("not reached");
    };
    assert_eq!(r.fields, 2);
    assert_eq!(spans[0].quoting, Quoting::Quoted);
    assert_eq!(spans[0].slice(bom_q), b"a");
    Ok(())
}

#[test]
fn error_show_formats_variant_names_and_offsets() -> Result<()> {
    for (err, variant, off) in ERR_SHOW_CASES {
        let s = format!("{err:?}");
        assert!(s.contains(variant), "show variant: {s}");
        assert!(s.contains(off), "show offset: {s}");
    }
    Ok(())
}

#[test]
fn chunk_cut_trims_trailing_partial_lines_at_newline_boundaries() -> Result<()> {
    assert_eq!(chunk_cut(b""), 0);
    assert_eq!(chunk_cut(b"abcdef"), 6);
    assert_eq!(chunk_cut(b"a\nbcdef"), 7);
    assert_eq!(chunk_cut(b"abc\ndef"), 4);
    assert_eq!(chunk_cut(b"abc\nde\nf"), 7);
    let mut wide = Vec::<u8>::with_capacity(96);
    push_rep(&mut wide, b'a', 70);
    wide.push(b'\n');
    push_rep(&mut wide, b'b', 10);
    assert_eq!(chunk_cut(&wide), 71);
    Ok(())
}

#[test]
fn format_quoting_rewrite_and_row_count_match_the_rfc_4180_and_tsv_tables() -> Result<()> {
    let opts = Options::RFC4180;
    let tsv = Options::TSV;
    for (label, input, want_rows, want_out) in FMT_CASES {
        assert!(
            count_rows(input, &opts)? == want_rows,
            "{label}: count_rows"
        );
        let got = rewrite_bytes(input, opts)?;
        assert_eq!(got, want_out, "{label}");
    }
    assert_eq!(count_rows(b"a\nb\nc\n", &opts)?, 3);
    assert_eq!(count_rows(b"a\nb\nc", &opts)?, 3);
    assert_eq!(count_rows(b"a\r\n\r\nb", &opts)?, 3);
    assert_eq!(count_rows(b"\"a\r\nb\"\n\n", &opts)?, 2);
    assert_eq!(&rewrite_bytes(b"a\tb\n", tsv)?, b"a\tb\n");
    assert_eq!(&rewrite_bytes(b"\"a\tb\"\tc\n", tsv)?, b"\"a\tb\"\tc\n");
    assert_eq!(count_rows(b"a\tb\nc\td\n", &tsv)?, 2);
    let mut spans: Vec<FieldSpan> = vec![];
    assert!(parse_row(b"", 0, &opts, 1, &mut spans)?.is_none());
    assert_eq!(spans.len(), 0);
    assert_eq!(first_row(b"abc", opts, &mut spans)?.fields, 1);
    assert_eq!(
        spans[0],
        FieldSpan {
            start: 0,
            end: 3,
            quoting: Quoting::Plain
        }
    );
    let r_blank = first_row(b"\n", opts, &mut spans)?;
    assert_eq!(r_blank.fields, 0);
    assert_eq!(r_blank.next, 1);
    assert_eq!(first_row(b"\"a\"\"b\",c\n", opts, &mut spans)?.fields, 2);
    assert_eq!(spans[0].quoting, Quoting::Escaped);
    assert_eq!(spans[0].slice(b"\"a\"\"b\",c\n"), b"a\"\"b");
    let _ = first_row(b"\"\"\"\"", opts, &mut spans)?;
    assert_eq!(spans[0].quoting, Quoting::Escaped);
    let mut u = Vec::<u8>::new();
    unescape_into(b"\"\"\"\"", &opts, spans[0].start, spans[0].end, &mut u);
    assert_eq!(&u, b"\"");
    assert_eq!(first_row(b"\"\"", opts, &mut spans)?.fields, 1);
    assert_eq!(
        spans[0],
        FieldSpan {
            start: 1,
            end: 1,
            quoting: Quoting::Quoted
        }
    );
    let _ = first_row(b"\"ab\"cd,x\"y\n", opts, &mut spans)?;
    assert_eq!(spans[0].quoting, Quoting::Plain);
    assert_eq!(spans[0].slice(b"\"ab\"cd,x\"y\n"), b"\"ab\"cd");
    assert_eq!(spans[1].slice(b"\"ab\"cd,x\"y\n"), b"x\"y");
    let _ = first_row(b"a\"b", opts, &mut spans)?;
    assert_eq!(spans[0].slice(b"a\"b"), b"a\"b");
    assert_eq!(first_row(b"a,b,,d,", opts, &mut spans)?.fields, 5);
    assert_eq!(spans[2].start, spans[2].end);
    assert_eq!(spans[4].start, spans[4].end);
    let _ = first_row(b"alpha,\"be\"\"ta\",gamma", opts, &mut spans)?;
    assert_eq!(
        spans[0],
        FieldSpan {
            start: 0,
            end: 5,
            quoting: Quoting::Plain
        }
    );
    assert_eq!(spans[1].slice(b"alpha,\"be\"\"ta\",gamma"), b"be\"\"ta");
    assert_eq!(
        spans[2],
        FieldSpan {
            start: 15,
            end: 20,
            quoting: Quoting::Plain
        }
    );
    assert_eq!(first_row(b"\"a\nb\nc\"", opts, &mut spans)?.line, 3);
    assert_eq!(first_row(b"\"a\nb\",tail", opts, &mut spans)?.line, 2);
    assert_eq!(first_row(b"\"a\nb\"\n", opts, &mut spans)?.line, 3);
    let (bq, bq_ln) = parse_all_fields(b"\n\"\"\n\n\"\"\r\n", opts)?;
    assert_eq!(bq.len(), 4);
    assert_eq!(bq_ln, 5);
    assert_eq!(bq[0].len(), 0);
    assert_eq!(bq[1].len(), 1);
    assert_eq!(bq[1][0].len(), 0);
    assert_eq!(bq[2].len(), 0);
    assert_eq!(bq[3].len(), 1);
    assert_eq!(bq[3][0].len(), 0);
    let cr_in = b"\"a\r\nb\"\r\n\"c\r\"\n\"d\"\"\r\ne\",f\r";
    let (cr_r, cr_ln) = parse_all_fields(cr_in, opts)?;
    assert_eq!(cr_r.len(), 3);
    assert_eq!(cr_ln, 7);
    assert_eq!(&cr_r[0][0], b"a\r\nb");
    assert_eq!(&cr_r[1][0], b"c\r");
    assert_eq!(&cr_r[2][0], b"d\"\r\ne");
    assert_eq!(
        &rewrite_bytes(cr_in, opts)?,
        b"\"a\r\nb\"\n\"c\r\"\n\"d\"\"\r\ne\",f\n"
    );
    let (rag, _) = parse_all_fields(b",\n,a\na,\n,,\n\"\"\n\na,b,c,d", opts)?;
    let rag_lens: Vec<usize> = vec![2, 2, 2, 3, 1, 0, 4];
    assert_eq!(
        rag.iter().map(|row| row.len()).collect::<Vec<_>>(),
        rag_lens
    );
    assert_eq!(rag[1][1][0], b'a');
    assert_eq!(rag[2][0][0], b'a');
    assert_eq!(first_row(b",", opts, &mut spans)?.fields, 2);
    assert_eq!(first_row(b"a,", opts, &mut spans)?.fields, 2);
    let raw: &[u8] = b"\x00\xff\x80,\"\xc0\xaf\x00\"\"\xed\xa0\x80,\xfe\"\n";
    let (bin, bin_ln) = parse_all_fields(raw, opts)?;
    assert_eq!(bin.len(), 1);
    assert_eq!(bin_ln, 2);
    assert_eq!(&bin[0][0], b"\x00\xff\x80");
    assert_eq!(&bin[0][1], b"\xc0\xaf\x00\"\xed\xa0\x80,\xfe");
    let (bin_rt, _) = parse_all_fields(&rewrite_bytes(raw, opts)?, opts)?;
    assert_eq!(bin, bin_rt);
    Ok(())
}

#[test]
fn every_error_variant_reports_exact_1_based_line_and_byte_offset() -> Result<()> {
    for (label, input, opts) in OK_CAP_CASES {
        assert!(
            parse_all_error(input, opts).is_none(),
            "{label}: expected ok"
        );
        assert_cursor_eq_parse(input, opts)?;
    }
    for (label, input, opts, want) in ERR_CASES {
        let w: Option<Error> = Some(want);
        let eo = with_lines(opts, LineTrack::On);
        let lo = with_lines(opts, LineTrack::Off);
        assert!(parse_all_error(input, eo) == w, "{label}: parse_all");
        assert!(cursor_all_error(input, lo) == w, "{label}: cursor_all");
        assert!(scan_all_error(input, eo) == w, "{label}: scan_all");
        assert!(count_rows_error(input, opts) == w, "{label}: count_rows");
        assert!(
            count_prefix_error(input, 0, 1, opts, PrefixEnd::Eof) == w,
            "{label}: count_prefix"
        );
    }
    // Long (>= 64 B) UnclosedQuote (200 trailing lines) and FieldTooLarge with >= 64 B remaining tail.
    let opts = Options::RFC4180;
    let mut long_u = Vec::<u8>::with_capacity(2048);
    long_u.extend_from_slice(b"col1,col2\nval,\"never_closed\n");
    for i in 0..200 {
        long_u.extend_from_slice(b"more,lines,");
        push_num(&mut long_u, i);
        long_u.push(b'\n');
    }
    let luv = &long_u;
    let mut cur = Cursor::new(0, 1);
    let mut spans: Vec<FieldSpan> = vec![];
    assert_eq!(
        scan_all_error(luv, opts),
        Some(fault(Problem::UnclosedQuote, 2, 15))
    );
    assert!(cur.next_row(luv, &opts, &mut spans)?.is_some());
    assert_eq!(
        cursor_error(&mut cur, luv, opts),
        Some(fault(Problem::UnclosedQuote, 2, 15))
    );
    assert_eq!(cur.at, 10);
    assert_eq!(cur.line, 2);
    let mut big_f = Vec::<u8>::new();
    big_f.extend_from_slice(b"ok,\"");
    for _ in 0..120 {
        big_f.extend_from_slice(b"abcdefghij\"\"");
    }
    big_f.extend_from_slice(
        b"\",trailing_padding_bytes_so_remaining_tail_exceeds_sixty_four_bytes_at_rejection\n",
    );
    let o1k = Options {
        max_field_bytes: 1024,
        max_fields_per_row: 65536,
        ..Options::RFC4180
    };
    let wf: Option<Error> = Some(fault(Problem::FieldTooLarge, 1, 4));
    assert_eq!(scan_all_error(&big_f, o1k), wf);
    assert_eq!(row_error_at(&big_f, 0, 1, o1k), wf);
    assert_eq!(record_error_at(&big_f, 0, 1, o1k), wf);
    assert_all_hostile_agree(&big_f, o1k);
    // Long (>= 64 B) counter SIMD paths for all 5 variants plus mid-stream prefix line 10.
    let mut d1 = Vec::<u8>::new();
    d1.push(b'"');
    push_rep(&mut d1, b'a', 72);
    let mut d2 = Vec::<u8>::new();
    d2.extend_from_slice(b"h1,h2\nrow_ok,row_ok\nx,\"");
    push_rep(&mut d2, b'a', 64);
    d2.extend_from_slice(b"\ntail\n");
    let mut d3 = Vec::<u8>::new();
    push_rep(&mut d3, b'a', 70);
    d3.extend_from_slice(b"\"tail\n");
    let mut d4 = Vec::<u8>::new();
    d4.extend_from_slice(b"q,ok,\"");
    push_rep(&mut d4, b'b', 70);
    d4.extend_from_slice(b"\"junk\n");
    let mut d5 = Vec::<u8>::new();
    d5.extend_from_slice(b"a,");
    push_rep(&mut d5, b'b', 100);
    let mut d6 = Vec::<u8>::new();
    d6.push(b'a');
    for _ in 0..70 {
        d6.extend_from_slice(b",a");
    }
    assert_counters_match_scan(&d1, LAZY);
    assert_counters_match_scan(&d2, LAZY);
    assert_counters_match_scan(&d3, STRICT_LAZY);
    assert_counters_match_scan(&d4, STRICT_LAZY);
    assert_counters_match_scan(
        &d5,
        Options {
            max_field_bytes: 64,
            track_lines: false,
            ..Options::RFC4180
        },
    );
    assert_counters_match_scan(
        &d6,
        Options {
            max_fields_per_row: 65,
            track_lines: false,
            ..Options::RFC4180
        },
    );
    assert_eq!(
        count_rows_error(&d1, LAZY),
        Some(fault(Problem::UnclosedQuote, 1, 1))
    );
    assert_eq!(
        count_rows_error(&d2, LAZY),
        Some(fault(Problem::UnclosedQuote, 3, 23))
    );
    assert_eq!(
        count_prefix_error(b"q,r\nc,d\ne,\"open\nx", 4, 10, LAZY, PrefixEnd::Eof),
        Some(fault(Problem::UnclosedQuote, 11, 11))
    );
    assert!(count_prefix_error(b"q,r\nc,d\ne,\"open\nx", 4, 10, LAZY, PrefixEnd::More).is_none());
    let mut bare_p = Vec::<u8>::with_capacity(512);
    bare_p.extend_from_slice(b"q,r\nc,d\ne,\"x\"junk\n");
    for _ in 0..40 {
        bare_p.extend_from_slice(b"pad,pad\n");
    }
    assert_eq!(
        count_prefix_error(&bare_p, 4, 10, STRICT_LAZY, PrefixEnd::More),
        Some(fault(Problem::TrailingAfterQuote, 11, 14))
    );
    // All 5 variants after a >64 B multiline CRLF + bare-CR prefix (each field <= 20 B, <= 3 cols)
    // report the exact tail error across eager and lazy entrypoints.
    let pfx = b"h1,h2,h3\r\n\"multi\nline\r\nvalue\",ok,\"bare\rcr\"\r1234567890123456,1234567890123456,c\n";
    assert_eq!(pfx.len(), 79);
    let tails: [(&[u8], Options, Error); 5] = [(b"ok,\"unclosed\nquoted\nfield_exceeding_sixty_four_bytes_012345678901234567890123456789", LAZY, fault(Problem::UnclosedQuote, 7, 83)), (b"ok,mid\"quote,end\n", STRICT_LAZY, fault(Problem::BareQuote, 7, 86)), (b"ok,\"quoted\"junk,end\n", STRICT_LAZY, fault(Problem::TrailingAfterQuote, 7, 91)), (b"ok,this_field_is_definitely_over_twenty_bytes_long,end\n", CAP20_LAZY, fault(Problem::FieldTooLarge, 7, 83)), (b"a,b,c,d\n", COLS3_LAZY, fault(Problem::TooManyFields, 7, 86))];
    for (tail, onl, want) in tails {
        let mut b = Vec::<u8>::with_capacity(256);
        b.extend_from_slice(pfx);
        b.extend_from_slice(tail);
        assert_eq!(
            scan_all_error(&b, with_lines(onl, LineTrack::On)),
            Some(want)
        );
        assert_all_hostile_agree(&b, onl);
    }
    // Custom start anchors (at = 4, line = 7), short and >64 B long.
    let anchors: [(&[u8], usize, usize, Options, Error); 7] = [
        (
            b"a,b\nc,\"x\"y\n",
            4,
            7,
            STRICT_LAZY,
            fault(Problem::TrailingAfterQuote, 7, 10),
        ),
        (
            b"a,b\nc,\"x\"y\n",
            4,
            1,
            STRICT_LAZY,
            fault(Problem::TrailingAfterQuote, 1, 10),
        ),
        (
            b"a,b\nc,\"open",
            4,
            7,
            STRICT_LAZY,
            fault(Problem::UnclosedQuote, 7, 7),
        ),
        (
            b"p,q\n\"m\nn\"x\n",
            4,
            7,
            STRICT_LAZY,
            fault(Problem::TrailingAfterQuote, 8, 10),
        ),
        (
            b"p,q\nr,s\"t\n",
            4,
            7,
            STRICT_LAZY,
            fault(Problem::BareQuote, 7, 8),
        ),
        (
            b"p,q\nabcd\n",
            4,
            7,
            Options {
                max_field_bytes: 3,
                track_lines: false,
                ..Options::RFC4180
            },
            fault(Problem::FieldTooLarge, 7, 5),
        ),
        (
            b"p,q\nr,s,t\n",
            4,
            7,
            Options {
                max_fields_per_row: 2,
                track_lines: false,
                ..Options::RFC4180
            },
            fault(Problem::TooManyFields, 7, 9),
        ),
    ];
    for (src, at, ln, o, want) in anchors {
        assert_eq!(row_error_at(src, at, ln, o), Some(want));
        assert_eq!(
            row_error_at(src, at, ln, with_lines(o, LineTrack::On)),
            Some(want)
        );
        assert_eq!(record_error_at(src, at, ln, o), Some(want));
    }
    let mut lb = Vec::<u8>::with_capacity(256);
    lb.extend_from_slice(
        b"p,q\nq,\"line1\nline2 padded past sixty four bytes 012345678901234567890123456789\"",
    );
    let junk_at = lb.len();
    lb.extend_from_slice(b"junk\n");
    assert!(junk_at > 64);
    assert_eq!(
        row_error_at(&lb, 4, 7, STRICT_LAZY),
        Some(fault(Problem::TrailingAfterQuote, 8, junk_at + 1))
    );
    assert_eq!(
        row_error_at(&lb, 4, 7, STRICT),
        Some(fault(Problem::TrailingAfterQuote, 8, junk_at + 1))
    );
    Ok(())
}

#[test]
fn fieldspan_slice_and_write_span_clamp_out_of_bounds_spans_without_trapping() -> Result<()> {
    let data: &[u8] = b"alpha,beta";
    let mut out = Vec::<u8>::new();
    assert_eq!(
        FieldSpan {
            start: 0,
            end: 5,
            quoting: Quoting::Plain
        }
        .slice(data),
        b"alpha"
    );
    assert_eq!(
        FieldSpan {
            start: 6,
            end: 10,
            quoting: Quoting::Plain
        }
        .slice(data),
        b"beta"
    );
    assert_eq!(
        FieldSpan {
            start: 10,
            end: 10,
            quoting: Quoting::Plain
        }
        .slice(data)
        .len(),
        0
    );
    for sp in CLAMP_SPANS.iter().copied() {
        assert_eq!(sp.slice(data).len(), 0);
        write_span(&mut out, b"hello,world", sp, &Options::RFC4180);
    }
    assert_eq!(out.len(), 0);
    Ok(())
}

#[test]
fn owned_records_support_reuse_raw_access_out_of_range_lookup_and_clear() -> Result<()> {
    let data: &[u8] = b"first,\"a\"\"b\",2\nsecond,,4\n";
    let mut rec = OwnedRecord::with_capacity(64);
    let Some(row) = parse_record(data, 0, &Options::RFC4180, 1, &mut rec)? else {
        panic!("not reached");
    };
    assert_eq!(rec.len(), 3);
    assert_eq!(rec.byte_len(), 9);
    assert_eq!(rec.field(0), b"first");
    assert_eq!(rec.field(1), b"a\"b");
    assert_eq!(rec.field(2), b"2");
    assert_eq!(rec.raw(), b"first,\"a\"\"b\",2");
    assert_eq!(rec.field(3).len(), 0);
    assert!(parse_record(data, row.next, &Options::RFC4180, row.line, &mut rec)?.is_some());
    assert_eq!(rec.len(), 3);
    assert_eq!(rec.byte_len(), 7);
    assert_eq!(rec.field(0), b"second");
    assert_eq!(rec.field(2), b"4");
    rec.clear();
    assert_eq!(rec.len(), 0);
    assert!(rec.is_empty());
    assert_eq!(rec.byte_len(), 0);
    assert_eq!(rec.raw().len(), 0);
    Ok(())
}

#[test]
fn for_each_row_propagates_uncaught_fail_from_inline_block_on_plain_lf_and_quoted_input()
-> Result<()> {
    let opts = Options::RFC4180;
    let lf: &[u8] = b"a,b\n1,2,3\n4,5,6\n";
    let q: &[u8] = b"\"a\",b\n1,\"2\",3\n4,5,6\n";
    assert_eq!(plain_kind(lf, &opts) as u8, 1);
    assert!(plain_kind(q, &opts) as u8 != 1);
    let got_lf = stop_at_three_fields(lf, opts)?;
    let got_q = stop_at_three_fields(q, opts)?;
    assert_eq!(got_lf, 2);
    assert_eq!(got_q, 2);
    Ok(())
}

// Cursor invalidation, anchors, sinks, and owned-vs-borrowed parity
#[test]
fn cursor_invalidates_its_cached_mask_on_seek_dialect_swap_and_shorter_slices() -> Result<()> {
    let comma = Options::RFC4180;
    let mut spans: Vec<FieldSpan> = vec![];
    let mut buf = Vec::<u8>::with_capacity(200);
    buf.extend_from_slice(b"r1a,r1b\nr2a,r2b\nr3a,r3b\nr4a,r4b\n");
    push_rep(&mut buf, b'p', 120);
    buf.extend_from_slice(b"\nr6a,r6b\nr7a,r7b\n");
    let v = &buf;
    let mut cur = Cursor::new(0, 1);
    let seeks: [(usize, usize, usize, &[u8]); 5] = [
        (0, 1, 8, b"r1a"),
        (0, 1, 8, b"r1a"),
        (16, 3, 24, b"r3a"),
        (153, 6, 161, b"r6a"),
        (8, 2, 16, b"r2a"),
    ];
    for (at, ln, want_next, want_f0) in seeks {
        cur.at = at;
        cur.line = ln;
        let Some(r) = cur.next_row(v, &comma, &mut spans)? else {
            panic!("not reached");
        };
        assert_eq!(r.next, want_next);
        assert_eq!(r.fields, 2);
        assert_eq!(spans[0].slice(v), want_f0);
    }
    let mut md = Vec::<u8>::with_capacity(128);
    md.extend_from_slice(b"a,b\nc;d,e\nf,g\n");
    push_rep(&mut md, b'x', 80);
    let mut cd = Cursor::new(0, 1);
    assert!(cd.next_row(&md, &comma, &mut spans)?.is_some());
    assert!(matches!(
        cd.next_row(
            &md,
            &Options {
                delimiter: b';',
                ..Options::RFC4180
            },
            &mut spans
        )?,
        Some(Row { fields: 2, .. })
    ));
    assert_eq!(spans[0].slice(&md), b"c");
    assert_eq!(spans[1].slice(&md), b"d,e");
    let mut mq = Vec::<u8>::with_capacity(128);
    mq.extend_from_slice(b"a,b\n'c,d',\"e\"\n");
    push_rep(&mut mq, b'y', 80);
    let mut cq = Cursor::new(0, 1);
    assert!(cq.next_row(&mq, &comma, &mut spans)?.is_some());
    assert!(matches!(
        cq.next_row(
            &mq,
            &Options {
                quote: b'\'',
                ..Options::RFC4180
            },
            &mut spans
        )?,
        Some(Row { fields: 2, .. })
    ));
    assert!(!(spans[0].quoting == Quoting::Plain));
    assert_eq!(spans[0].slice(&mq), b"c,d");
    assert_eq!(spans[1].quoting, Quoting::Plain);
    assert_eq!(spans[1].slice(&mq), b"\"e\"");
    let mut lb = Vec::<u8>::with_capacity(200);
    push_rep(&mut lb, b'a', 70);
    lb.extend_from_slice(b"\nb,c\nd,e\n");
    push_rep(&mut lb, b'z', 80);
    let mut cl = Cursor::new(0, 1);
    assert!(cl.next_row(&lb, &comma, &mut spans)?.is_some());
    assert!(matches!(
        cl.next_row(&lb, &comma, &mut spans)?,
        Some(Row { next: 75, .. })
    ));
    let med = &lb[0..79];
    assert!(matches!(
        cl.next_row(med, &comma, &mut spans)?,
        Some(Row { fields: 2, .. })
    ));
    assert_eq!(spans[0].slice(med), b"d");
    assert_eq!(spans[1].slice(med), b"e");
    let mut cs = Cursor::new(0, 1);
    assert!(cs.next_row(v, &comma, &mut spans)?.is_some());
    assert!(matches!(
        cs.next_row(b"12345678x,y\n", &comma, &mut spans)?,
        Some(Row { fields: 2, .. })
    ));
    assert_eq!(spans[0].slice(b"12345678x,y\n"), b"x");
    for n in 28..36 {
        for suffix in [&b"\",tail\n"[..], b"\"\"end\",tail\n", b"\r\nend\",tail\n"] {
            let mut qb = Vec::<u8>::with_capacity(128);
            qb.push(b'"');
            push_rep(&mut qb, b'k', n);
            qb.extend_from_slice(suffix);
            push_rep(&mut qb, b'w', 70);
            assert_cursor_eq_parse(&qb, comma)?;
        }
    }
    let mut row64 = Vec::<u8>::with_capacity(160);
    for i in 0..64 {
        if i > 0 {
            row64.push(b',');
        }
        row64.push(b'a');
    }
    row64.push(b'\n');
    assert_eq!(
        parse_all_error(
            &row64,
            Options {
                max_fields_per_row: 63,
                ..Options::RFC4180
            }
        ),
        Some(fault(Problem::TooManyFields, 1, 127))
    );
    assert!(
        parse_all_error(
            &row64,
            Options {
                max_fields_per_row: 64,
                ..Options::RFC4180
            }
        )
        .is_none()
    );
    assert!(
        parse_all_error(
            &row64,
            Options {
                max_fields_per_row: 65,
                ..Options::RFC4180
            }
        )
        .is_none()
    );
    let mut ce = Cursor::new(0, 1);
    assert!(matches!(
        ce.next_row(b"ok,1\n\"unclosed", &comma, &mut spans)?,
        Some(Row {
            next: 5,
            line: 2,
            ..
        })
    ));
    assert_eq!(
        cursor_error(&mut ce, b"ok,1\n\"unclosed", comma),
        Some(fault(Problem::UnclosedQuote, 2, 6))
    );
    assert_eq!(ce.at, 5);
    assert_eq!(ce.line, 2);
    Ok(())
}

#[test]
fn lazy_and_eager_cursors_keep_anchors_across_resets_multiline_quotes_and_mixed_scans() -> Result<()>
{
    let short: &[u8] = b"p,q\n\"m\nn\",ok\nok,1\r\na,b\nq,\"x\"y\n";
    let want: Option<Error> = Some(fault(Problem::TrailingAfterQuote, 11, 29));
    let mut cur = Cursor::new(4, 7);
    let mut spans: Vec<FieldSpan> = vec![];
    for wn in [13, 19, 23] {
        let Some(r) = cur.next_row(short, &STRICT_LAZY, &mut spans)? else {
            panic!("not reached");
        };
        assert_eq!(
            r,
            Row {
                next: wn,
                fields: 2,
                line: 0
            }
        );
    }
    assert_eq!(cur.at, 23);
    assert_eq!(cur.line, 0);
    assert_eq!(cursor_error(&mut cur, short, STRICT_LAZY), want);
    cur.line = 60;
    assert_eq!(
        cursor_error(&mut cur, short, STRICT_LAZY),
        Some(fault(Problem::TrailingAfterQuote, 60, 29))
    );
    assert_eq!(cur.at, 23);
    cur.line = 0;
    assert_eq!(cursor_error(&mut cur, short, STRICT_LAZY), want);
    assert_eq!(cur.at, 23);
    assert_eq!(cur.line, 0);
    let mut ecur = Cursor::new(4, 7);
    for (wn, wl) in [(13, 9), (19, 10), (23, 11)] {
        let Some(r) = ecur.next_row(short, &STRICT, &mut spans)? else {
            panic!("not reached");
        };
        assert_eq!(
            r,
            Row {
                next: wn,
                fields: 2,
                line: wl
            }
        );
    }
    assert_eq!(cursor_error(&mut ecur, short, STRICT), want);
    let mut scur = Cursor::new(4, 7);
    let mut sink = NoopSink {};
    for _ in 0..3 {
        assert!(matches!(
            scur.scan_row(short, &STRICT_LAZY, &mut sink)?,
            Some(Row { line: 0, .. })
        ));
    }
    assert_eq!(scan_row_error(&mut scur, short, STRICT_LAZY), want);
    assert_eq!(scur.at, 23);
    assert_eq!(scur.line, 0);
    cur.reset(4, 40);
    for _ in 0..3 {
        let _ = cur.next_row(short, &STRICT_LAZY, &mut spans)?;
    }
    assert_eq!(
        cursor_error(&mut cur, short, STRICT_LAZY),
        Some(fault(Problem::TrailingAfterQuote, 44, 29))
    );
    cur.at = 4;
    cur.line = 60;
    for _ in 0..3 {
        let _ = cur.next_row(short, &STRICT_LAZY, &mut spans)?;
    }
    assert_eq!(
        cursor_error(&mut cur, short, STRICT_LAZY),
        Some(fault(Problem::TrailingAfterQuote, 64, 29))
    );
    let mut b = Vec::<u8>::with_capacity(160);
    b.extend_from_slice(b"p,q\n\"m\nn\",ok\n");
    for _ in 0..7 {
        b.extend_from_slice(b"row,ok\n");
    }
    b.extend_from_slice(b"crlf,ok\r\n");
    assert_eq!(b.len(), 71);
    b.extend_from_slice(b"q,\"x\"y\n");
    let mut bcur = Cursor::new(4, 7);
    for _ in 0..9 {
        assert!(matches!(
            bcur.next_row(&b, &STRICT_LAZY, &mut spans)?,
            Some(Row { line: 0, .. })
        ));
    }
    assert_eq!(bcur.at, 71);
    assert_eq!(
        cursor_error(&mut bcur, &b, STRICT_LAZY),
        Some(fault(Problem::TrailingAfterQuote, 17, 77))
    );
    let mut sr = StreamReader::new(STRICT_LAZY);
    sr.feed(short);
    sr.finish();
    for wl in [2, 4, 5, 6] {
        let StreamStep::Row(row) = sr.next_row(&mut spans)? else {
            panic!("not reached");
        };
        assert_eq!(row.fields, 2);
        assert_eq!(row.line, wl);
    }
    let sr_err: Option<Error> = sr.next_row(&mut spans).err();
    assert_eq!(sr_err, Some(fault(Problem::TrailingAfterQuote, 6, 29)));
    let mut sr2 = StreamReader::new(STRICT_LAZY);
    let h1 = sr2.feed_sink(&short[0..19], &mut sink)?;
    assert_eq!(h1.rows, 3);
    assert_eq!(h1.line, 5);
    let sr2_err: Option<Error> = sr2.feed_sink(&short[19..short.len()], &mut sink).err();
    assert_eq!(sr2_err, Some(fault(Problem::TrailingAfterQuote, 6, 29)));
    let mut mb = Vec::<u8>::with_capacity(96);
    mb.extend_from_slice(b"a\nb\n");
    push_rep(&mut mb, b'x', 64);
    mb.extend_from_slice(b",\"x\"y\n");
    let mut mc = Cursor::new(0, 1);
    assert!(matches!(
        mc.next_row(&mb, &STRICT_LAZY, &mut spans)?,
        Some(Row {
            next: 2,
            fields: 1,
            line: 0
        })
    ));
    assert_eq!(mc.line, 0);
    assert!(matches!(
        mc.next_row(&mb, &STRICT, &mut spans)?,
        Some(Row {
            next: 4,
            fields: 1,
            line: 3
        })
    ));
    assert_eq!(mc.line, 3);
    assert_eq!(
        cursor_error(&mut mc, &mb, STRICT_LAZY),
        Some(fault(Problem::TrailingAfterQuote, 3, 73))
    );
    assert_eq!(mc.at, 4);
    assert_eq!(mc.line, 3);
    let multi: &[u8] = b"p,q\n\"m\nn\",ok\nok,1\r\nq,\"x\"y\n";
    let mut mc2 = Cursor::new(4, 7);
    assert!(matches!(
        mc2.next_row(multi, &STRICT_LAZY, &mut spans)?,
        Some(Row {
            next: 13,
            fields: 2,
            line: 0
        })
    ));
    assert_eq!(mc2.line, 0);
    assert!(matches!(
        mc2.next_row(multi, &STRICT, &mut spans)?,
        Some(Row {
            next: 19,
            fields: 2,
            line: 10
        })
    ));
    assert_eq!(mc2.line, 10);
    assert_eq!(
        cursor_error(&mut mc2, multi, STRICT_LAZY),
        Some(fault(Problem::TrailingAfterQuote, 10, 25))
    );
    assert_eq!(mc2.at, 19);
    assert_eq!(mc2.line, 10);
    let ldata: &[u8] = b"a,b\r\n\"m\r\nn\",c\r\n\r\nd\n\"q\"\"x\ny\",z";
    let mut got_e: Vec<usize> = vec![];
    let mut got_l: Vec<usize> = vec![];
    let want_e: Vec<usize> = vec![2, 4, 5, 6, 7];
    let want_l: Vec<usize> = vec![0, 0, 0, 0, 0];
    for_each_row(ldata, &Options::RFC4180, |row, _fs| {
        got_e.push(row.line);
        Ok(())
    })?;
    for_each_row(ldata, &LAZY, |row, _fs| {
        got_l.push(row.line);
        Ok(())
    })?;
    assert_eq!(got_e, want_e);
    assert_eq!(got_l, want_l);
    let mut ds_e = DigestSink::new(FieldDecode::Unescape);
    assert_eq!(
        scan_all(ldata, &Options::RFC4180, &mut ds_e)?,
        ScanStats {
            rows: 5,
            fields: 7,
            line: 7
        }
    );
    let (st_l, ds_l) = fold_all(
        ldata,
        &LAZY,
        DigestSink {
            last_line: 999,
            ..DigestSink::new(FieldDecode::Unescape)
        },
    )?;
    assert_eq!(
        st_l,
        ScanStats {
            rows: 5,
            fields: 7,
            line: 0
        }
    );
    assert_eq!(ds_l.last_line, 0);
    assert_eq!(ds_l.max_line, 0);
    assert_eq!(ds_l.hash, ds_e.hash);
    Ok(())
}

#[test]
fn rowsink_fieldsink_and_for_each_row_agree_across_64_rows_and_256_column_spill() -> Result<()> {
    let opts = Options::RFC4180;
    let mut mix = Vec::<u8>::with_capacity(1024);
    mix.extend_from_slice(b"plain,\"quoted,1\",\"esc\"\"2\"\r\n\r\n");
    for i in 0..64 {
        if i > 0 {
            mix.push(b',');
        }
        push_num(&mut mix, i);
    }
    mix.push(b'\n');
    for i in 0..80 {
        if i > 0 {
            mix.push(b',');
        }
        if (i % 7) == 0 {
            mix.extend_from_slice(b"\"q\"\"v\"");
        } else {
            push_num(&mut mix, i + 100);
        }
    }
    mix.push(b'\n');
    let mut want_rows: Vec<Row> = vec![];
    let mut want_all: Vec<FieldSpan> = vec![];
    let mut cur_sp: Vec<FieldSpan> = vec![];
    let mut cur = Cursor::new(0, 1);
    while let Some(r) = cur.next_row(&mix, &opts, &mut cur_sp)? {
        want_rows.push(r);
        for sp in cur_sp.iter().copied() {
            want_all.push(sp);
        }
    }
    let raw_s = assert_raw_cursor_eq_scan(&mix, opts)?;
    assert_eq!(raw_s.rows, 4);
    assert_eq!(raw_s.fields, want_all.len());
    assert_eq!(raw_s.fields, 147);
    assert_eq!(raw_s.quoted, 1);
    assert_eq!(raw_s.escaped, 13);
    assert_eq!(raw_s.plain, 133);
    let mut got_rows: Vec<Row> = vec![];
    let mut got_all: Vec<FieldSpan> = vec![];
    for_each_row(&mix, &opts, |r, fields| {
        got_rows.push(r);
        for sp in fields.iter().copied() {
            got_all.push(sp);
        }
        Ok(())
    })?;
    assert_eq!(got_rows.len(), want_rows.len());
    assert_eq!(got_all.len(), want_all.len());
    for i in 0..want_rows.len() {
        assert_eq!(got_rows[i], want_rows[i]);
    }
    for i in 0..want_all.len() {
        assert_eq!(got_all[i], want_all[i]);
    }
    assert_all_entry_parity(&mix, opts)?;
    let mut buf = Vec::<u8>::with_capacity(8192);
    for r in 0..75 {
        if r == 17 {
            buf.extend_from_slice(b"\r\n");
        } else if (r % 3) == 0 {
            buf.extend_from_slice(
                b"\"a\"\"b\nc\",plain,\"\"\"q\"\"\",1234567890123456789012345678901234567890\r\n",
            );
        } else if (r % 3) == 1 {
            buf.extend_from_slice(b"x,y,\"z\rw\"\r");
        } else {
            buf.extend_from_slice(b"u,v,w,\"long_quoted_field_exceeding_sixty_four_bytes_to_exercise_skip_quoted_64_path_0123456789\"\n");
        }
    }
    for c in 0..300 {
        if c > 0 {
            buf.push(b',');
        }
        buf.extend_from_slice(if (c % 11) == 0 {
            &b"\"e\"\"f\""[..]
        } else {
            &b"col"[..]
        });
    }
    buf.push(b'\n');
    for _ in 0..5 {
        buf.extend_from_slice(b"after,spill,\"ok\"\"!\"\n");
    }
    assert_eq!(count_rows(&buf, &opts)?, 81);
    assert_eager_lazy_parity(&buf, opts)?;
    let mut sticky = Vec::<u8>::with_capacity(2048);
    for _ in 0..4 {
        for c in 0..90 {
            if c > 0 {
                sticky.push(b',');
            }
            push_num(&mut sticky, c);
        }
        sticky.push(b'\n');
    }
    sticky.extend_from_slice(b"a,b,c\n\nx\n");
    let mut counts: Vec<usize> = vec![];
    let want_c: Vec<usize> = vec![90, 90, 90, 90, 3, 0, 1];
    for_each_row(&sticky, &opts, |row, fs| {
        assert_eq!(fs.len(), row.fields);
        counts.push(row.fields);
        Ok(())
    })?;
    assert_eq!(counts, want_c);
    Ok(())
}

#[test]
fn owned_records_match_borrowed_spans_on_edges_non_utf_8_wide_and_plain_row_fast_paths()
-> Result<()> {
    let opts = Options::RFC4180;
    let edges: [&[u8]; 15] = [
        &b""[..],
        b"a",
        b"a\n",
        b"a,b,c\n",
        b"\n",
        b"a,,c\n",
        b"a,b,\n",
        b"\"\"\n",
        b"\"a\"\"b\"\n",
        b"\"a,b\",\"c\nd\",e\r\n",
        b"\"\"\"\"\n",
        b"a\r\nb\rc\n",
        b"a,b\n\nc\n",
        b",\n",
        b"x,\"one two\",\"p\"\"q\",\n\nz\n",
    ];
    for src in edges {
        assert_owned_eq_borrowed(src, opts)?;
    }
    assert_eq!(plain_kind(b"a,b,c\n1,2,3\n", &opts) as u8, 1);
    assert_eq!(plain_kind(b"a,b,c\r\n1,2,3\r\n", &opts) as u8, 2);
    assert_owned_eq_borrowed(b"a,b,c\n1,2,3\n", opts)?;
    assert_owned_eq_borrowed(b"a,b,c\r\n1,2,3\r\n", opts)?;
    let mut wide = Vec::<u8>::with_capacity(4096);
    push_rep(&mut wide, b'a', 200);
    wide.extend_from_slice(b",\"b\"\"c\",");
    push_rep(&mut wide, b'd', 300);
    wide.extend_from_slice(b",\"");
    push_rep(&mut wide, b'e', 150);
    wide.extend_from_slice(b"\"\"tail\",z\n");
    for i in 0..300 {
        if i > 0 {
            wide.push(b',');
        }
        if (i % 3) == 0 {
            wide.extend_from_slice(b"\"q\"\"v\"");
        } else {
            push_num(&mut wide, i);
        }
    }
    wide.push(b'\n');
    assert_owned_eq_borrowed(&wide, opts)?;
    let mut p256 = Vec::<u8>::with_capacity(512);
    push_rep(&mut p256, b'x', 260);
    p256.extend_from_slice(b"pp,pp,,\"a\"\"b\",\"q\r\nr\"\r\nz,\"c\"\"d\"\r\n");
    assert_eq!(plain_kind(&p256, &opts) as u8, 0);
    assert_owned_eq_borrowed(&p256, opts)?;
    let pbad: &[u8] = b"a\xff\xfe,1\x80\x1f2\x1e\n\xff,x\n";
    let qbad: &[u8] = b"\"\xff\x1f\"\"\x1e\xfe\",x\x80\n\"a\"\"b\"\r\n";
    assert_eq!(plain_kind(pbad, &opts) as u8, 1);
    assert!(plain_kind(qbad, &opts) as u8 != 1);
    assert_owned_eq_borrowed(pbad, opts)?;
    assert_owned_eq_borrowed(qbad, opts)?;
    let mut spill = Vec::<u8>::with_capacity(1024);
    for i in 0..300 {
        if i > 0 {
            spill.push(b',');
        }
        if i == 123 {
            spill.extend_from_slice(b"\"q\"\"r\xff\x1f\"");
        } else {
            spill.push(b'a');
        }
    }
    spill.extend_from_slice(b"\r\n\"s\"\"t\",b\r\n");
    assert_owned_eq_borrowed(&spill, opts)?;
    assert_owned_eq_borrowed(&spill, LAZY)?;
    let mut roll = Vec::<u8>::with_capacity(2048);
    for i in 0..80 {
        roll.extend_from_slice(if (i % 3) == 0 {
            &b"\"a\"\"b\nc\",d,e\r\n"[..]
        } else if (i % 3) == 1 {
            &b"\"q\"\"r\",x\n"[..]
        } else {
            &b"m,\"n\"\"o\"\r\n"[..]
        });
    }
    assert_owned_eq_borrowed(&roll, opts)?;
    assert_owned_eq_borrowed(&roll, LAZY)?;
    // Multi-row plain ASCII CSV (> 256 B) covering empty, single-field, and multi-field rows
    // straddling 64-byte boundaries so record_try_plain_row and write_plain_offs execute.
    let mut plain = Vec::<u8>::new();
    plain.extend_from_slice(b"a,b,c\n");
    plain.extend_from_slice(b"\n");
    plain.extend_from_slice(
        b"alpha,beta,gamma,delta,epsilon,zeta,eta,theta,iota,kappa,lambda,mu,nu,xi\n",
    );
    plain.extend_from_slice(b"solo\n");
    plain.extend_from_slice(
        b"1,22,333,4444,55555,666666,7777777,88888888,999999999,0,aa,bb,cc,dd,ee,ff,gg\n",
    );
    plain.extend_from_slice(b"x,y\n");
    for _ in 0..8 {
        plain.extend_from_slice(b"p,q,r,s,t,u,v,w\n");
    }
    assert_owned_eq_borrowed(&plain, opts)?;
    assert_owned_eq_borrowed(&plain, LAZY)?;
    assert_owned_eq_borrowed(&plain, STRICT)?;
    Ok(())
}

pub fn owned_records_match_borrowed_spans_on_seeded_inputs_run(seed: u64) -> Result<()> {
    let opts = Options::RFC4180;
    let alpha: [u8; 12] = [
        b',', b'"', b'\r', b'\n', 0, 0xff, 0x80, 0x1f, b'a', b'b', b' ', b'\t',
    ];
    let plain_a: [u8; 5] = [0, 0xff, 0x80, b'x', b'y'];
    let mut t = Tape::new(seed);
    for _ in 0..48 {
        let mut b = Vec::<u8>::with_capacity(256);
        for _ in 0..t.pick(8) {
            for c in 0..t.pick(7) {
                if c > 0 {
                    b.push(b',');
                }
                if t.bool() {
                    b.push(b'"');
                    for _ in 0..t.pick(16) {
                        let ch = alpha[t.pick(alpha.len())];
                        if ch == b'"' {
                            b.extend_from_slice(b"\"\"");
                        } else {
                            b.push(ch);
                        }
                    }
                    b.push(b'"');
                } else {
                    for _ in 0..t.pick(12) {
                        b.push(plain_a[t.pick(plain_a.len())]);
                    }
                }
            }
            b.extend_from_slice(if t.bool() { &b"\r\n"[..] } else { &b"\n"[..] });
        }
        assert_owned_eq_borrowed(&b, if t.bool() { opts } else { LAZY })?;
    }
    Ok(())
}

#[test]
fn owned_records_match_borrowed_spans_on_seeded_inputs() -> Result<()> {
    for seed in 0..SEEDS {
        owned_records_match_borrowed_spans_on_seeded_inputs_run(seed)?;
    }
    Ok(())
}

// Seeded hostile entrypoint parity and writer round-trip
#[test]
fn every_scanner_entrypoint_agrees_on_wide_huge_cap_and_crlf_straddling_inputs() -> Result<()> {
    let opts = Options::RFC4180;
    let mut ub = Vec::<u8>::with_capacity(1024);
    push_rep(&mut ub, b'p', 170);
    ub.extend_from_slice(b",\"");
    push_rep(&mut ub, b'q', 80);
    ub.extend_from_slice(b"\"\"\r\n");
    push_rep(&mut ub, b'r', 90);
    ub.extend_from_slice(b"\"\r\n");
    push_rep(&mut ub, b'x', 80);
    ub.push(b',');
    push_rep(&mut ub, b'y', 150);
    ub.extend_from_slice(b",\"");
    push_rep(&mut ub, b'z', 150);
    ub.extend_from_slice(b"\"\n");
    let uopts = Options {
        strict_quotes: true,
        max_field_bytes: usize::MAX,
        max_fields_per_row: usize::MAX,
        ..Options::RFC4180
    };
    let mut usp: Vec<FieldSpan> = vec![];
    let mut ucur = Cursor::new(0, 1);
    let Some(ur1) = ucur.next_row(&ub, &uopts, &mut usp)? else {
        panic!("not reached");
    };
    assert_eq!(ur1.fields, 2);
    assert_eq!(ur1.line, 3);
    assert_eq!(usp[0].end - usp[0].start, 170);
    assert_eq!(usp[1].quoting, Quoting::Escaped);
    let Some(ur2) = ucur.next_row(&ub, &uopts, &mut usp)? else {
        panic!("not reached");
    };
    assert_eq!(ur2.fields, 3);
    assert_eq!(ur2.line, 4);
    assert_eq!(usp[1].end - usp[1].start, 150);
    assert_eq!(usp[2].end - usp[2].start, 150);
    assert!(ucur.next_row(&ub, &uopts, &mut usp)?.is_none());
    assert_all_entry_parity(&ub, uopts)?;
    assert_eq!(
        count_rows_prefix(&ub, 0, 1, &uopts, true)?,
        CountResult {
            consumed: ub.len(),
            rows: 2,
            line: 4
        }
    );
    let mut sp: Vec<FieldSpan> = vec![];
    let r_ml = first_row(b"\"line1\nline2\"after,ok\nrow2,val\n", opts, &mut sp)?;
    assert_eq!(r_ml.fields, 2);
    assert_eq!(r_ml.line, 3);
    assert_eq!(
        sp[0].slice(b"\"line1\nline2\"after,ok\nrow2,val\n"),
        b"\"line1\nline2\"after"
    );
    let mut wide = Vec::<u8>::with_capacity(4096);
    for r in 0..40 {
        for c in 0..50 {
            if c > 0 {
                wide.push(b',');
            }
            let m = (r + c) % 11;
            if m == 0 {
            } else if m == 1 {
                wide.extend_from_slice(b"\"\"");
            } else if m == 2 {
                wide.extend_from_slice(b"\"a,b\"");
            } else if m == 3 {
                wide.extend_from_slice(b"\"x,y,z\"");
            } else if m == 4 && (r % 5) == 0 {
                wide.extend_from_slice(b"\"multi\r\nin_blk\"");
            } else if m == 5 && (r % 7) == 0 {
                wide.extend_from_slice(b"\"esc\"\"q\"");
            } else if m == 6 && (r % 13) == 0 {
                wide.extend_from_slice(b"bare\"in_loose");
            } else {
                push_num(&mut wide, r * 100 + c);
            }
        }
        wide.extend_from_slice(if (r % 2) == 0 {
            &b"\n"[..]
        } else {
            &b"\r\n"[..]
        });
    }
    wide.extend_from_slice(b"\n\r\nlast,\"tail,ok\"");
    assert_all_entry_parity(&wide, opts)?;
    let _ = assert_raw_cursor_eq_scan(&wide, opts)?;
    let mut crlf64 = Vec::<u8>::with_capacity(200);
    crlf64.extend_from_slice(b"a,b,");
    push_rep(&mut crlf64, b'k', 59);
    crlf64.extend_from_slice(b"\r\nc,d,e\r\n\"f\"\r\ng,h");
    assert_all_entry_parity(&crlf64, opts)?;
    Ok(())
}

pub fn every_scanner_entrypoint_agrees_on_seeded_hostile_buffers_run(seed: u64) -> Result<()> {
    let fixed_lens: [usize; 10] = [0, 1, 63, 64, 65, 127, 128, 129, 255, 256];
    let mut t = Tape::new(seed);
    for trial in 0..96 {
        let d = trial % 3;
        let o = Options {
            delimiter: if d == 0 {
                b','
            } else if d == 1 {
                b'\t'
            } else {
                b';'
            },
            quote: if d == 2 { b'\'' } else { b'"' },
            strict_quotes: (trial & 1) == 1 || t.bool(),
            max_field_bytes: if (trial % 4) == 0 {
                64
            } else if (trial % 7) == 0 {
                5
            } else {
                256
            },
            max_fields_per_row: if (trial % 5) == 0 {
                65
            } else if (trial % 11) == 0 {
                3
            } else {
                1024
            },
            track_lines: (trial & 2) == 0,
        };
        let alpha: [u8; 10] = [
            o.delimiter,
            o.quote,
            b'\r',
            b'\n',
            0,
            0xff,
            0x80,
            b'a',
            b'z',
            b' ',
        ];
        let len = if trial < fixed_lens.len() {
            fixed_lens[trial]
        } else {
            t.uint_span(1, 220)
        };
        let mut buf = Vec::<u8>::with_capacity(len);
        for _ in 0..len {
            buf.push(alpha[t.pick(alpha.len())]);
        }
        assert_all_hostile_agree(&buf, o);
    }
    Ok(())
}

#[test]
fn every_scanner_entrypoint_agrees_on_seeded_hostile_buffers() -> Result<()> {
    for seed in 0..SEEDS {
        every_scanner_entrypoint_agrees_on_seeded_hostile_buffers_run(seed)?;
    }
    Ok(())
}

#[test]
fn writer_and_quote_detection_match_dialect_tables_and_boundary_lengths() -> Result<()> {
    let opts = Options::RFC4180;
    let tsv = Options::TSV;
    let deg = Options {
        delimiter: b'"',
        quote: b'"',
        ..Options::RFC4180
    };
    let mut out = Vec::<u8>::new();
    write_field(&mut out, b"plain", &opts);
    out.push(b',');
    write_field(&mut out, b"a,b", &opts);
    out.push(b',');
    write_field(&mut out, b"say \"hi\"", &opts);
    out.push(b',');
    write_field(&mut out, b"two\nlines", &opts);
    assert_eq!(&out, b"plain,\"a,b\",\"say \"\"hi\"\"\",\"two\nlines\"");
    assert!(!needs_quotes(b"", &opts));
    out.clear();
    write_field(&mut out, b"", &opts);
    assert_eq!(out.len(), 0);
    let specials: [u8; 4] = *b",\"\n\r";
    for n in [1, 7, 15, 16, 17, 31, 32, 33, 48, 63, 64, 65, 96, 127, 129] {
        let mut clean = Vec::<u8>::with_capacity(n);
        push_rep(&mut clean, b'a', n);
        assert!(!needs_quotes(&clean, &opts));
        assert_eq!(find_quote_need(&clean, b',', b'"'), n);
        for sp in specials.iter().copied() {
            for pos in [0, n / 2, n - 1] {
                let mut b2 = Vec::<u8>::with_capacity(n);
                push_rep(&mut b2, b'a', n);
                b2[pos] = sp;
                assert_eq!(find_quote_need(&b2, b',', b'"'), pos);
                assert!(needs_quotes(&b2, &opts));
                out.clear();
                write_field(&mut out, &b2, &opts);
                assert_eq!(out.len(), n + (if sp == b'"' { 3 } else { 2 }));
            }
        }
        let mut bc = Vec::<u8>::with_capacity(n);
        push_rep(&mut bc, b'a', n);
        bc[n - 1] = b',';
        let mut bt = Vec::<u8>::with_capacity(n);
        push_rep(&mut bt, b'a', n);
        bt[n - 1] = b'\t';
        assert!(!needs_quotes(&bc, &tsv));
        assert!(needs_quotes(&bt, &tsv));
    }
    assert_eq!(
        find_quote_need(b"01234\r6789\"12345,789\n12345678901", b',', b'"'),
        5
    );
    out.clear();
    write_field(&mut out, b"01234567890123456,89\"12\"45", &opts);
    assert_eq!(&out, b"\"01234567890123456,89\"\"12\"\"45\"");
    out.clear();
    write_field(&mut out, b"\"012345678901234567890123456789\"", &opts);
    assert_eq!(&out, b"\"\"\"012345678901234567890123456789\"\"\"");
    for n in 0..=65 {
        let mut b = Vec::<u8>::with_capacity(n);
        for k in 0..n {
            b.push((97 + (k % 26)) as u8);
        }
        out.clear();
        write_field(&mut out, &b, &opts);
        assert_eq!(&out, &b);
        if n > 0 {
            b[n - 1] = b'"';
            out.clear();
            write_field(&mut out, &b, &opts);
            assert_eq!(out.len(), n + 3);
        }
    }
    let e0 = FieldSpan {
        start: 0,
        end: 0,
        quoting: Quoting::Plain,
    };
    out.clear();
    write_row(&mut out, b",", &[], &opts);
    assert_eq!(&out, b"\n");
    out.clear();
    write_row(&mut out, b",", &[e0], &opts);
    assert_eq!(&out, b"\"\"\n");
    out.clear();
    write_row(
        &mut out,
        b",",
        &[
            e0,
            FieldSpan {
                start: 1,
                end: 1,
                quoting: Quoting::Plain,
            },
        ],
        &opts,
    );
    assert_eq!(&out, b",\n");
    out.clear();
    write_row(
        &mut out,
        b"a,b,c",
        &[
            FieldSpan {
                start: 0,
                end: 3,
                quoting: Quoting::Plain,
            },
            FieldSpan {
                start: 4,
                end: 5,
                quoting: Quoting::Plain,
            },
        ],
        &opts,
    );
    assert_eq!(&out, b"\"a,b\",c\n");
    let raw_p = b"alpha,beta;x,gamma'y";
    let sp_p: [FieldSpan; 3] = [
        FieldSpan {
            start: 0,
            end: 5,
            quoting: Quoting::Plain,
        },
        FieldSpan {
            start: 6,
            end: 12,
            quoting: Quoting::Plain,
        },
        FieldSpan {
            start: 13,
            end: 20,
            quoting: Quoting::Plain,
        },
    ];
    out.clear();
    write_row(&mut out, raw_p, &sp_p, &opts);
    assert_eq!(&out, b"alpha,beta;x,gamma'y\n");
    out.clear();
    write_row(&mut out, raw_p, &sp_p, &tsv);
    assert_eq!(&out, b"alpha\tbeta;x\tgamma'y\n");
    out.clear();
    write_row(&mut out, raw_p, &sp_p, &SEMI_SQ);
    assert_eq!(&out, b"alpha;'beta;x';'gamma''y'\n");
    out.clear();
    write_row(&mut out, raw_p, &sp_p, &deg);
    assert_eq!(&out, b"alpha\"beta;x\"gamma'y\n");
    out.clear();
    write_row(
        &mut out,
        b"a\"b",
        &[
            FieldSpan {
                start: 0,
                end: 1,
                quoting: Quoting::Plain,
            },
            FieldSpan {
                start: 2,
                end: 3,
                quoting: Quoting::Plain,
            },
        ],
        &deg,
    );
    assert_eq!(&out, b"a\"b\n");
    out.clear();
    write_row(
        &mut out,
        raw_p,
        &[
            sp_p[2],
            FieldSpan {
                start: 99,
                end: 50,
                quoting: Quoting::Escaped,
            },
            sp_p[0],
        ],
        &opts,
    );
    assert_eq!(&out, b"gamma'y,,alpha\n");
    let mut rb = Vec::<u8>::new();
    rb.extend_from_slice(b"\"\"\nalpha,beta,gamma\n01234567890123456789,abcdefghijklmnopqrstuvwxyz,ABCDEFGHIJKLMNOPQRSTUVWXYZ,98765432109876543210\nhas\ttab,plain\nk,\"he\"\"llo\",v\n");
    push_rep(&mut rb, b'c', 140);
    rb.extend_from_slice(b",end\n");
    let rv = &rb;
    let mut c1 = Cursor::new(0, 1);
    let mut rec = OwnedRecord::new();
    let mut w_csv = Vec::<u8>::new();
    let mut w_tsv = Vec::<u8>::new();
    while c1.next_record(rv, &opts, &mut rec)?.is_some() {
        write_record(&mut w_csv, &rec, &opts);
        write_record(&mut w_tsv, &rec, &tsv);
    }
    let mut c2 = Cursor::new(0, 1);
    let mut sp: Vec<FieldSpan> = vec![];
    let mut w_rw = Vec::<u8>::new();
    while c2.next_row(rv, &opts, &mut sp)?.is_some() {
        write_row(&mut w_rw, rv, &sp, &tsv);
    }
    let mut want_tsv = Vec::<u8>::new();
    want_tsv.extend_from_slice(b"\"\"\nalpha\tbeta\tgamma\n01234567890123456789\tabcdefghijklmnopqrstuvwxyz\tABCDEFGHIJKLMNOPQRSTUVWXYZ\t98765432109876543210\n\"has\ttab\"\tplain\nk\t\"he\"\"llo\"\tv\n");
    push_rep(&mut want_tsv, b'c', 140);
    want_tsv.extend_from_slice(b"\tend\n");
    assert_eq!(&w_csv, rv);
    assert_eq!(&w_tsv, &want_tsv);
    assert_eq!(&w_tsv, &w_rw);
    let empty: Vec<Vec<Vec<u8>>> = vec![];
    for cfg in [opts, STRICT, tsv, SEMI_SQ_STRICT] {
        assert_eq!(&rewrite_bytes(&format_rows_bytes(&empty, cfg), cfg)?, b"");
    }
    Ok(())
}

pub fn writer_round_trips_and_stays_idempotent_on_seeded_rows_run(seed: u64) -> Result<()> {
    let alpha: [u8; 16] = [
        b',', b'\t', b';', b'"', b'\'', b'\r', b'\n', 0, 0xef, 0xbb, 0xbf, 0xff, 0x80, b'a', b'b',
        b' ',
    ];
    let configs: [Options; 4] = [Options::RFC4180, STRICT, Options::TSV, SEMI_SQ_STRICT];
    let mut t = Tape::new(seed);
    for _ in 0..80 {
        let cfg = configs[t.pick(configs.len())];
        let nrows = t.pick(8);
        let mut rows = Vec::with_capacity(nrows);
        for _ in 0..nrows {
            let shape = t.pick(10);
            let ncols = if shape == 0 {
                0
            } else if shape <= 2 {
                1
            } else {
                t.uint_span(1, 6)
            };
            let mut row = Vec::with_capacity(ncols);
            for _ in 0..ncols {
                let flen = if shape == 1 { 0 } else { t.pick(16) };
                let mut f = Vec::with_capacity(flen);
                for _ in 0..flen {
                    f.push(alpha[t.pick(alpha.len())]);
                }
                row.push(f);
            }
            rows.push(row);
        }
        let enc = format_rows_bytes(&rows, cfg);
        let ev = &enc;
        let (dec, _) = parse_all_fields(ev, cfg)?;
        assert_eq!(dec, rows);
        assert_eq!(count_rows(ev, &cfg)?, rows.len());
        assert_eq!(ev, &rewrite_bytes(ev, cfg)?);
    }
    Ok(())
}

#[test]
fn writer_round_trips_and_stays_idempotent_on_seeded_rows() -> Result<()> {
    for seed in 0..SEEDS {
        writer_round_trips_and_stays_idempotent_on_seeded_rows_run(seed)?;
    }
    Ok(())
}

// Unescape reference, kernels, and large-scratch streaming
#[test]
fn simd_unescape_into_matches_scalar_reference_across_short_fields_lone_quotes_and_high_bytes()
-> Result<()> {
    let opts = Options::RFC4180;
    let mut out = Vec::<u8>::new();
    let fill: [u8; 5] = [0xFF, 0x00, 0xA2, 0x23, b'm'];
    for len in 0..26 {
        for pos in 0..=len {
            for qrun in [1, 2] {
                let mut b = Vec::<u8>::with_capacity(32);
                for i in 0..len {
                    b.push(if i >= pos && i < pos + qrun {
                        b'"'
                    } else {
                        fill[i % fill.len()]
                    });
                }
                unescape_into(&b, &opts, 0, b.len(), &mut out);
                assert_eq!(&out, &ref_unescape(&b, b'"', 0, b.len()));
            }
        }
    }
    let mut q256 = Vec::<u8>::with_capacity(260);
    push_rep(&mut q256, b'"', 256);
    for n in [256, 255] {
        unescape_into(&q256, &opts, 0, n, &mut out);
        assert_eq!(out.len(), 128);
        assert_eq!(&out, &ref_unescape(&q256, b'"', 0, n));
    }
    for qch in [0xFF_u8, 0x00] {
        let mut hi = Vec::<u8>::with_capacity(32);
        hi.push(0);
        hi.push(0x80);
        push_rep(&mut hi, qch, 12);
        hi.push(0xFE);
        hi.push(qch);
        unescape_into(
            &hi,
            &Options {
                quote: qch,
                ..Options::RFC4180
            },
            0,
            hi.len(),
            &mut out,
        );
        assert_eq!(&out, &ref_unescape(&hi, qch, 0, hi.len()));
    }
    for len in [
        15, 16, 17, 31, 32, 33, 47, 48, 49, 63, 64, 65, 79, 80, 81, 127, 128, 129, 143, 144,
    ] {
        for pos in [
            0, 1, 14, 15, 16, 30, 31, 32, 46, 47, 48, 62, 63, 64, 78, 79, 80, 126, 127, 128,
        ] {
            if pos >= len {
                continue;
            }
            for run in [2, 1, 5, 4] {
                let mut b = Vec::<u8>::with_capacity(len + 8);
                for i in 0..len {
                    b.push(if i >= pos && i < pos + run {
                        b'"'
                    } else if (i % 9) == 4 {
                        0xFF
                    } else if (i % 9) == 7 {
                        0
                    } else {
                        b'a'
                    });
                }
                unescape_into(&b, &opts, 0, b.len(), &mut out);
                assert_eq!(&out, &ref_unescape(&b, b'"', 0, b.len()));
            }
        }
    }
    let mut db = Vec::<u8>::new();
    for _ in 0..15 {
        db.extend_from_slice(b"ab\"\"");
    }
    db.extend_from_slice(b"xyz\"\"end");
    unescape_into(&db, &opts, 0, db.len(), &mut out);
    assert_eq!(&out, &ref_unescape(&db, b'"', 0, db.len()));
    let mut dst = Vec::<u8>::new();
    push_rep(&mut dst, 0, db.len() + 64);
    let dsl = &mut dst[..];
    let dn = unescape_to_slice(&db, b'"', dsl);
    assert_eq!(&dsl[0..dn], &out);
    let mut lone = Vec::<u8>::new();
    for _ in 0..15 {
        lone.extend_from_slice(b"ab\"\"");
    }
    lone.extend_from_slice(b"x\"yz");
    unescape_into(&lone, &opts, 0, lone.len(), &mut out);
    assert_eq!(&out, &ref_unescape(&lone, b'"', 0, lone.len()));
    unescape_into(b"\"\"\"\"\"\"", &opts, 0, 6, &mut out);
    assert_eq!(&out, b"\"\"\"");
    unescape_into(b"a\"b\"", &opts, 0, 4, &mut out);
    assert_eq!(&out, b"a\"b\"");
    let mut big = Vec::<u8>::with_capacity(320);
    push_rep(&mut big, b'p', 150);
    big.extend_from_slice(b"\"\"");
    push_rep(&mut big, b'q', 140);
    unescape_into(&big, &opts, 0, big.len(), &mut out);
    assert_eq!(out.len(), 291);
    assert_eq!(out[149], b'p');
    assert_eq!(out[150], b'"');
    assert_eq!(out[151], b'q');
    for (s, e) in [(0, 5), (2, 9), (3, 3), (4, 2)] {
        out.extend_from_slice(b"stale");
        unescape_into(b"a\"\"b", &opts, s, e, &mut out);
        assert_eq!(out.len(), 0);
    }
    unescape_into(b"a\"\"b", &opts, 0, 4, &mut out);
    assert_eq!(&out, b"a\"b");
    Ok(())
}

#[test]
fn unescape_kernels_cover_scalar_short_out_drop64_straddle_parity_short_paired_and_scratch_bounds()
-> Result<()> {
    let opts = Options::RFC4180;
    for len in [32, 33, 62, 63] {
        for kind in [
            UnescField::EndsAndMidEven,
            UnescField::EndsAndMidOdd,
            UnescField::AllPairsLead,
            UnescField::AllPairsTrail,
            UnescField::EndPair,
        ] {
            let f = make_unesc_field(len, kind, b'"');
            for prefix in [0, 17] {
                check_drop64(&f, prefix, 127, 128);
                check_drop64(&f, prefix, 128, 128);
                if matches!(kind, UnescField::EndsAndMidEven | UnescField::AllPairsTrail) {
                    check_drop64(&f, prefix, 63, 128);
                    check_drop64(&f, prefix, 64, 128);
                    check_drop64(&f, prefix, 128, 127);
                }
            }
        }
    }
    for kind in [UnescField::EndsAndMidEven, UnescField::AllPairsLead] {
        let f64 = make_unesc_field(64, kind, b'"');
        check_drop64(&f64, 0, 128, 128);
        check_drop64(&f64, 17, 128, 128);
    }
    let mut sc = Vec::<u8>::new();
    push_rep(&mut sc, 0xCD, 128);
    let sc_sl = &mut sc[0..128];
    let f63 = make_unesc_field(63, UnescField::AllPairsTrail, b'"');
    let d63 = pad_unescape(&f63, 17, 65, 0);
    assert_eq!(
        unescape_short_drops(&d63, 17, 63, drop_mask_of(&f63, b'"') | (1 << 63), sc_sl),
        32
    );
    assert_eq!(&sc_sl[0..32], &ref_unescape(&f63, b'"', 0, 63));
    let f32 = make_unesc_field(32, UnescField::EndsAndMidEven, b'"');
    let d32 = pad_unescape(&f32, 17, 96, 0);
    assert_eq!(
        unescape_short_drops(
            &d32,
            17,
            32,
            drop_mask_of(&f32, b'"') | (1 << 32) | (1 << 63),
            sc_sl
        ),
        29
    );
    assert_eq!(&sc_sl[0..29], &ref_unescape(&f32, b'"', 0, 32));
    for len in [32, 33, 62, 63, 64] {
        for kind in [
            UnescField::EndsAndMidEven,
            UnescField::EndsAndMidOdd,
            UnescField::AllPairsLead,
            UnescField::AllPairsTrail,
        ] {
            let f = make_unesc_field(len, kind, b'"');
            check_straddle(&f, 11, 127 - len, 4112);
            check_straddle(&f, 11, 128 - len, 4112);
            for tail in [15, 16] {
                for scl in [4111, 4112] {
                    check_straddle(&f, 11, tail, scl);
                }
            }
        }
    }
    check_straddle(&f63, 11, 65, 127);
    check_straddle(&f63, 11, 65, 128);
    let mut p1 = Vec::<u8>::new();
    push_rep(&mut p1, b'a', 10);
    p1.push(b'"');
    push_rep(&mut p1, b'b', 22);
    let mut p2 = Vec::<u8>::new();
    push_rep(&mut p2, b'a', 30);
    p2.push(b'"');
    push_rep(&mut p2, b'b', 32);
    let mut p3 = Vec::<u8>::new();
    push_rep(&mut p3, b'a', 62);
    p3.push(b'"');
    let mut p4 = Vec::<u8>::new();
    push_rep(&mut p4, b'"', 63);
    let mut p5 = Vec::<u8>::new();
    push_rep(&mut p5, b'a', 10);
    push_rep(&mut p5, b'"', 3);
    push_rep(&mut p5, b'b', 27);
    check_parity_rejected(&p1);
    check_parity_rejected(&p2);
    check_parity_rejected(&p3);
    check_parity_rejected(&p4);
    check_parity_rejected(&p5);
    // Even-count separated lone quotes (len 34): only try_unescape_short_paired rejects it (unescape_straddle assumes paired quotes).
    let mut p6 = Vec::<u8>::new();
    push_rep(&mut p6, b'a', 10);
    p6.push(b'"');
    push_rep(&mut p6, b'b', 5);
    p6.push(b'"');
    push_rep(&mut p6, b'c', 17);
    let even_d = pad_unescape(&p6, 0, 128 - 34, 0);
    let mut even_sc = Vec::<u8>::new();
    push_rep(&mut even_sc, 0xCD, 128);
    let even_sl = &mut even_sc[0..128];
    assert_eq!(unescape_short_pairs(&even_d, b'"', 0, 34, even_sl), None);
    let pos_d = pad_unescape(&f63, 0, 65, 0);
    assert_eq!(unescape_short_pairs(&pos_d, b'"', 0, 63, sc_sl), Some(32));
    assert_eq!(&sc_sl[0..32], &ref_unescape(&f63, b'"', 0, 63));
    for len in [32, 33, 62, 63, 64] {
        for kind in [UnescField::EndsAndMidEven, UnescField::AllPairsTrail] {
            let f = make_unesc_field(len, kind, b'"');
            for plain_len in [124 - len, 125 - len, 12, 13] {
                let mut csv = Vec::<u8>::with_capacity(256);
                push_rep(&mut csv, b'p', 50);
                csv.extend_from_slice(b",\"");
                csv.extend_from_slice(&f);
                csv.extend_from_slice(b"\",");
                push_rep(&mut csv, b't', plain_len);
                csv.push(b'\n');
                assert_all_entry_parity(&csv, opts)?;
            }
        }
    }
    let inb = make_unesc_field(61, UnescField::EndsAndMidEven, b'"');
    for plain_len in [63, 64] {
        let mut csv = Vec::<u8>::with_capacity(256);
        csv.push(b'"');
        csv.extend_from_slice(&inb);
        csv.extend_from_slice(b"\",");
        push_rep(&mut csv, b't', plain_len);
        csv.push(b'\n');
        assert_all_entry_parity(&csv, opts)?;
    }
    for prefix in [0, 7, 17] {
        for avail in [127, 128] {
            for need in [1, 2, 15, 16, 63, 64] {
                for kind in [
                    UnescField::Clean,
                    UnescField::EndsAndMidOdd,
                    UnescField::LoneAt0And2,
                    UnescField::EndTriple,
                    UnescField::AllQuotes,
                ] {
                    let f = make_unesc_field(need, kind, b'"');
                    let data = pad_unescape(&f, prefix, avail - need, b'"');
                    let want = ref_unescape(&f, b'"', 0, need);
                    let short = unescape_short_pairs(&data, b'"', prefix, need, sc_sl);
                    let paired = kind.is_paired(need);
                    if need <= 63 && avail >= 128 && paired {
                        assert_eq!(short, Some(want.len()));
                        assert_eq!(&sc_sl[0..want.len()], &want);
                    } else {
                        assert_eq!(short, None);
                    }
                    for init_len in [0, 16, 127, 128, 192] {
                        let mut out = Vec::<u8>::new();
                        push_rep(&mut out, 0xCD, init_len);
                        unescape_into(&data, &opts, prefix, prefix + need, &mut out);
                        assert_eq!(&out, &want);
                        if init_len == 0 && need <= 63 && avail >= 128 {
                            assert!(out.capacity() >= 128);
                        }
                    }
                }
            }
        }
    }
    for avail in [127, 128] {
        for kind in [
            UnescField::EndsAndMidOdd,
            UnescField::LoneAt0And2,
            UnescField::EndTriple,
        ] {
            let mut f = make_unesc_field(63, kind, b'\'');
            f[5] = b'"';
            let data = pad_unescape(&f, 0, avail - 63, b'\'');
            let mut out = Vec::<u8>::new();
            unescape_into(
                &data,
                &Options {
                    quote: b'\'',
                    ..Options::RFC4180
                },
                0,
                63,
                &mut out,
            );
            assert_eq!(&out, &ref_unescape(&f, b'\'', 0, 63));
            assert!(find(&out, 0, out.len(), b'"') < out.len());
        }
    }
    let mut b128 = Vec::<u8>::with_capacity(128);
    push_rep(&mut b128, b'x', 128);
    let mut sc127 = Vec::<u8>::new();
    push_rep(&mut sc127, 0xCD, 127);
    let sc127_sl = &mut sc127[0..127];
    assert_eq!(unescape_short_pairs(&b128, b'"', 0, 0, sc_sl), None);
    assert_eq!(unescape_short_pairs(&b128, b'"', 129, 1, sc_sl), None);
    assert_eq!(unescape_short_pairs(&b128, b'"', 0, 1, sc127_sl), None);
    assert_eq!(unescape_short_pairs(&b128, b'"', 0, 1, sc_sl), Some(1));
    // Direct check of the internal unescape_scalar short-buffer guard (out.len < src.len).
    let mut short_out: [u8; 3] = [0, 0, 0];
    assert_eq!(
        unescape_scalar(b"a\"\"bcdef", b'"', &mut short_out, 0, 0),
        3
    );
    assert_eq!(&short_out, b"a\"b");
    Ok(())
}

#[test]
fn fieldsink_unescape_delivers_collapsed_quotes_from_tiny_to_16_kib_fields() -> Result<()> {
    let opts = Options::RFC4180;
    let mut b1 = Vec::<u8>::with_capacity(6000);
    b1.extend_from_slice(
        b"\"a\"\"b\",\"01234567\"\"89abcdef\",\"tail_no_q_after_escape\"\"12345\"\n\"",
    );
    for _ in 0..900 {
        b1.extend_from_slice(b"abc\"\"");
    }
    b1.extend_from_slice(b"end\"\n");
    assert_all_entry_parity(&b1, opts)?;
    let mut b2 = Vec::<u8>::with_capacity(40000);
    b2.push(b'"');
    push_rep(&mut b2, b'A', 2500);
    b2.extend_from_slice(b"\"\"");
    push_rep(&mut b2, b'B', 2500);
    b2.extend_from_slice(b"\",plain_long_");
    push_rep(&mut b2, b'C', 300);
    b2.extend_from_slice(b"\n\"");
    for _ in 0..4200 {
        b2.extend_from_slice(b"xy\"\"");
    }
    b2.extend_from_slice(b"\",end\n\"a\"\"b\",ok\n");
    let mut ds = DigestSink::new(FieldDecode::Unescape);
    assert_eq!(scan_all(&b2, &opts, &mut ds)?.rows, 3);
    assert_eq!(ds.bytes, 17920);
    assert_all_entry_parity(&b2, opts)?;
    let mut b3 = Vec::<u8>::with_capacity(4096);
    b3.extend_from_slice(b"k,\"");
    for _ in 0..150 {
        b3.extend_from_slice(b"0123456789abcdef\"\"xyz");
    }
    b3.extend_from_slice(b"\",tail\n");
    let mut ds3 = DigestSink::new(FieldDecode::Unescape);
    assert_eq!(
        scan_all(&b3, &opts, &mut ds3)?,
        ScanStats {
            rows: 1,
            fields: 3,
            line: 2
        }
    );
    assert_eq!(ds3.bytes, 3005);
    Ok(())
}

// 64-byte and 256-byte SIMD seams, chunked indexing, and budgets
#[test]
fn quote_runs_closing_quote_seams_and_field_caps_hold_across_64_byte_blocks() -> Result<()> {
    let opts = Options::RFC4180;
    let mut out = Vec::<u8>::new();
    let mut spans: Vec<FieldSpan> = vec![];
    let runs: [(usize, usize, usize); 12] = [
        (63, 2, 10),
        (63, 2, 0),
        (61, 3, 0),
        (61, 4, 8),
        (60, 4, 5),
        (60, 5, 0),
        (62, 2, 0),
        (62, 3, 0),
        (0, 64, 0),
        (0, 128, 0),
        (0, 256, 0),
        (1, 256, 3),
    ];
    for lead in 0..2 {
        let lp = if lead == 0 { &b"\"\""[..] } else { &b"\n"[..] };
        for n in [0, 1, 61, 62, 63, 64, 65, 126, 127, 128, 129] {
            for tail_len in [0, 70] {
                let mut b = Vec::<u8>::with_capacity(256);
                b.push(b'"');
                b.extend_from_slice(lp);
                push_rep(&mut b, b'x', n);
                let want_end = b.len();
                b.push(b'"');
                if tail_len > 0 {
                    b.extend_from_slice(b",after,");
                    push_rep(&mut b, b'z', tail_len);
                }
                let r = first_row(&b, opts, &mut spans)?;
                assert_eq!(
                    spans[0],
                    FieldSpan {
                        start: 1,
                        end: want_end,
                        quoting: if lead == 0 {
                            Quoting::Escaped
                        } else {
                            Quoting::Quoted
                        }
                    }
                );
                assert_eq!(r.line, 1 + lead);
                assert_cursor_eq_parse(&b, opts)?;
            }
        }
        for (pad, nq, after_y) in runs {
            let mut b = Vec::<u8>::with_capacity(400);
            b.push(b'"');
            b.extend_from_slice(lp);
            push_rep(&mut b, b'a', pad);
            push_rep(&mut b, b'"', nq);
            if (nq % 2) == 0 {
                push_rep(&mut b, b'y', after_y);
                b.push(b'"');
            }
            let want_end = b.len() - 1;
            b.extend_from_slice(b",ok\n");
            push_rep(&mut b, b'w', 80);
            let bv = &b;
            let r = first_row(bv, opts, &mut spans)?;
            assert_eq!(r.fields, 2);
            assert_eq!(r.line, 2 + lead);
            assert_eq!(spans.len(), 2);
            assert_eq!(
                spans[0],
                FieldSpan {
                    start: 1,
                    end: want_end,
                    quoting: Quoting::Escaped
                }
            );
            assert_eq!(&bv[spans[1].start..spans[1].end], b"ok");
            unescape_into(bv, &opts, 1, want_end, &mut out);
            assert_eq!(&out, &ref_unescape(bv, b'"', 1, want_end));
            assert_cursor_eq_parse(bv, opts)?;
        }
        for mode in 0..5 {
            let mut b = Vec::<u8>::with_capacity(260);
            b.push(b'"');
            b.extend_from_slice(lp);
            push_rep(&mut b, b'a', if mode == 4 { 29 } else { 63 });
            b.extend_from_slice(if mode == 0 {
                &b"\r\nbbbbb\""[..]
            } else if mode == 1 {
                &b"\rx\""[..]
            } else if mode == 2 {
                &b"\r\r\n\""[..]
            } else {
                &b"\r\""[..]
            });
            b.push(b'\n');
            push_rep(&mut b, b'p', 70);
            let r = first_row(&b, opts, &mut spans)?;
            assert_eq!(r.line, 1 + count_newlines(&b, 0, r.next));
            assert_cursor_eq_parse(&b, opts)?;
        }
    }
    for cap in [63, 64, 65, 127, 128, 129] {
        let o = Options {
            max_field_bytes: cap,
            max_fields_per_row: 8,
            ..Options::RFC4180
        };
        for kind in 0..3 {
            let mut ok = Vec::<u8>::with_capacity(cap + 16);
            ok.push(b'"');
            if kind == 0 {
                push_rep(&mut ok, b'a', cap);
            } else if kind == 1 {
                ok.extend_from_slice(b"\"\"");
                push_rep(&mut ok, b'a', cap - 2);
            } else {
                ok.extend_from_slice(b"\"\"");
                push_rep(&mut ok, b'a', cap - 4);
                ok.extend_from_slice(b"\"\"");
            }
            ok.push(b'"');
            {
                assert!(parse_all_error(&ok, o).is_none());
                assert_eq!(count_rows(&ok, &o)?, 1);
            }
            ok.extend_from_slice(b",next");
            assert_cursor_eq_parse(&ok, o)?;
            let mut bad = Vec::<u8>::with_capacity(cap + 16);
            bad.push(b'"');
            if kind == 0 {
                push_rep(&mut bad, b'a', cap + 1);
            } else if kind == 1 {
                bad.extend_from_slice(b"\"\"");
                push_rep(&mut bad, b'a', cap - 1);
            } else {
                bad.extend_from_slice(b"\"\"");
                push_rep(&mut bad, b'a', cap - 3);
                bad.extend_from_slice(b"\"\"");
            }
            bad.extend_from_slice(b"\",tail");
            assert_eq!(
                parse_all_error(&bad, o),
                Some(fault(Problem::FieldTooLarge, 1, 1))
            );
        }
        let mut unc = Vec::<u8>::with_capacity(cap + 8);
        unc.extend_from_slice(b"\"\"\"");
        push_rep(&mut unc, b'u', cap - 2);
        {
            assert_eq!(
                parse_all_error(&unc, o),
                Some(fault(Problem::UnclosedQuote, 1, 1))
            );
        }
        unc.push(b'u');
        assert_eq!(
            parse_all_error(&unc, o),
            Some(fault(Problem::FieldTooLarge, 1, 1))
        );
    }
    let mut wide = Vec::<u8>::with_capacity(160);
    wide.extend_from_slice(b"x,");
    push_rep(&mut wide, b'a', 64);
    wide.extend_from_slice(b",z,w,q,r,s,t,u,v,1,2,3,4,5,6,7,8,9,0,a,b,c,d,e,f,g,h,i,j,k,l\n");
    assert_eq!(
        parse_all_error(
            &wide,
            Options {
                max_field_bytes: 62,
                max_fields_per_row: 64,
                ..Options::RFC4180
            }
        ),
        Some(fault(Problem::FieldTooLarge, 1, 3))
    );
    assert_eq!(
        parse_all_error(
            &wide,
            Options {
                max_field_bytes: 63,
                max_fields_per_row: 64,
                ..Options::RFC4180
            }
        ),
        Some(fault(Problem::FieldTooLarge, 1, 3))
    );
    assert!(
        parse_all_error(
            &wide,
            Options {
                max_field_bytes: 64,
                max_fields_per_row: 64,
                ..Options::RFC4180
            }
        )
        .is_none()
    );
    assert!(
        parse_all_error(
            &wide,
            Options {
                max_field_bytes: 65,
                max_fields_per_row: 64,
                ..Options::RFC4180
            }
        )
        .is_none()
    );
    let edge_in = b"\"a\r\r\nb\",\"c\n\rd\",\"e\r\"\n\"f\r\"\r\nlast";
    let (er, el) = parse_all_fields(edge_in, opts)?;
    assert_eq!(er.len(), 3);
    assert_eq!(el, 9);
    assert_eq!(el, 1 + count_newlines(edge_in, 0, edge_in.len()));
    assert_eq!(er[0].len(), 3);
    assert_eq!(er[1].len(), 1);
    assert_eq!(er[2].len(), 1);
    assert_eq!(&er[0][0], b"a\r\r\nb");
    assert_eq!(&er[0][1], b"c\n\rd");
    assert_eq!(&er[0][2], b"e\r");
    assert_eq!(&er[1][0], b"f\r");
    assert_eq!(&er[2][0], b"last");
    let mut row57 = Vec::<u8>::with_capacity(256);
    row57.extend_from_slice(
        b"a,\"b,c\nd\",e,f,g,h,i,j,k,l,m,n,o,p,q,r,s,t,u,v,w,x,y,z,\"0123456\",after,",
    );
    for _ in 0..30 {
        row57.extend_from_slice(b"v,");
    }
    let v57 = &row57;
    let r57 = first_row(v57, opts, &mut spans)?;
    assert_eq!(r57.fields, 57);
    assert_eq!(spans.len(), 57);
    assert_eq!(r57.line, 2);
    assert_eq!(r57.next, v57.len());
    assert_eq!(&v57[spans[0].start..spans[0].end], b"a");
    assert!(!(spans[1].quoting == Quoting::Plain));
    assert_eq!(&v57[spans[1].start..spans[1].end], b"b,c\nd");
    assert_eq!(&v57[spans[2].start..spans[2].end], b"e");
    assert!(!(spans[24].quoting == Quoting::Plain));
    assert_eq!(&v57[spans[24].start..spans[24].end], b"0123456");
    assert_eq!(&v57[spans[25].start..spans[25].end], b"after");
    assert_eq!(spans[56].start, v57.len());
    assert_eq!(spans[56].end, v57.len());
    let mut c63 = Vec::<u8>::with_capacity(132);
    c63.push(b'"');
    push_rep(&mut c63, b'a', 62);
    c63.extend_from_slice(b"\"\r\n");
    push_rep(&mut c63, b'x', 64);
    c63.push(b'\n');
    {
        let mut noop = NoopSink {};
        assert_eq!(
            scan_all(&c63, &STRICT, &mut noop)?,
            ScanStats {
                rows: 2,
                fields: 2,
                line: 3
            }
        );
        assert_eq!(count_rows(&c63, &STRICT)?, 2);
        assert_eq!(
            count_rows_prefix(&c63[0..66], 0, 1, &STRICT, true)?,
            CountResult {
                consumed: 66,
                rows: 1,
                line: 2
            }
        );
    }
    c63.truncate(64);
    push_rep(&mut c63, b'x', 64);
    for len in 65..129 {
        let wt: Option<Error> = Some(fault(Problem::TrailingAfterQuote, 1, 65));
        assert_eq!(scan_all_error(&c63[0..len], STRICT), wt);
        assert_eq!(count_rows_error(&c63[0..len], STRICT), wt);
    }
    for pad in 44..73 {
        for v in 0..4 {
            let mut b = Vec::<u8>::with_capacity(384);
            push_rep(&mut b, b'p', pad);
            b.push(b',');
            if v == 0 {
                b.extend_from_slice(b"\"short_unescaped\"");
            } else if v == 1 {
                b.extend_from_slice(b"\"short_\"\"escaped\"\"_ok\"");
            } else if v == 2 {
                b.extend_from_slice(b"\"multi\r\nline\nin\rreg\"");
            } else {
                b.push(b'"');
                push_rep(&mut b, b'L', 75);
                b.extend_from_slice(b"\"\"tail\"");
            }
            b.extend_from_slice(b",\"back_to_back_1\",\"back_\"\"2\"\"\nline\",\"");
            push_rep(&mut b, b'Q', 80);
            b.extend_from_slice(b"\",end\r\nnext,row\n");
            let sv = &b;
            assert_cursor_eq_parse(sv, opts)?;
            let mut seen_rows = 0;
            for_each_row(sv, &opts, |r, fields| {
                assert_eq!(r.fields, fields.len());
                seen_rows += 1;
                Ok(())
            })?;
            assert_eq!(seen_rows, 2);
            assert_eq!(count_rows(sv, &opts)?, 2);
        }
    }
    for pad in 0..80 {
        let mut b = Vec::<u8>::with_capacity(320);
        push_rep(&mut b, b'p', pad);
        b.extend_from_slice(b",\"back\"\"quote\",\"");
        push_rep(&mut b, b'x', 60);
        b.extend_from_slice(b"\"\"escaped\"\"yyy\",");
        push_rep(&mut b, b'z', 70);
        b.extend_from_slice(b",\r\nnext,row\n");
        assert_cursor_eq_parse(&b, opts)?;
        assert_cursor_eq_parse(&b, STRICT)?;
        let mut rs = rec_sink_new(true);
        assert_eq!(
            scan_all(&b, &opts, &mut rs)?,
            ScanStats {
                rows: 2,
                fields: 7,
                line: 3
            }
        );
        assert!(!rs.field_count_mismatch);
        assert_eq!(rs.quotings[0][1], Quoting::Escaped);
        assert_eq!(&rs.rows[0][1], b"back\"quote");
    }
    Ok(())
}

#[test]
fn upper_half_lanes_256_byte_fast_paths_and_680_case_boundary_sweep_match_oracle() -> Result<()> {
    let opts = Options::RFC4180;
    let mut spans: Vec<FieldSpan> = vec![];
    let mut noop = NoopSink {};
    let mut rb = Vec::<u8>::with_capacity(128);
    for i in 0..64 {
        rb.push(
            if i == 0 || i == 15 || i == 16 || i == 31 || i == 32 || i == 47 || i == 48 || i == 62 {
                b','
            } else if i == 63 {
                b'\n'
            } else {
                b'a'
            },
        );
    }
    push_rep(&mut rb, b'z', 20);
    rb.push(b'\n');
    let rv = &rb;
    assert_eq!(count_rows(rv, &opts)?, 2);
    let r0 = first_row(rv, opts, &mut spans)?;
    assert_eq!(r0.fields, 9);
    assert_eq!(r0.next, 64);
    assert_eq!(spans.len(), 9);
    assert_eq!(spans[0].start, 0);
    assert_eq!(spans[0].end, 0);
    assert_eq!(spans[3].start, 17);
    assert_eq!(spans[3].end, 31);
    assert_eq!(spans[4].start, 32);
    assert_eq!(spans[4].end, 32);
    assert_eq!(spans[7].start, 49);
    assert_eq!(spans[7].end, 62);
    assert_eq!(spans[8].start, 63);
    assert_eq!(spans[8].end, 63);
    assert_cursor_eq_parse(rv, opts)?;
    for pad in [29, 30, 31, 45, 46, 47, 60, 61, 62] {
        let mut qb = Vec::<u8>::with_capacity(160);
        qb.push(b'"');
        push_rep(&mut qb, b'x', pad);
        qb.extend_from_slice(b"\"\"\r\n");
        push_rep(&mut qb, b'y', 40);
        qb.extend_from_slice(b"\",tail\n");
        let qv = &qb;
        assert_eq!(count_rows(qv, &opts)?, 1);
        let qr = first_row(qv, opts, &mut spans)?;
        assert_eq!(qr.fields, 2);
        assert_eq!(qr.line, 3);
        assert_eq!(spans[0].quoting, Quoting::Escaped);
        assert_eq!(spans[1].quoting, Quoting::Plain);
        assert_eq!(&qv[spans[1].start..spans[1].end], b"tail");
        assert_cursor_eq_parse(qv, opts)?;
        if pad <= 48 {
            let mut tb = Vec::<u8>::with_capacity(64);
            tb.push(b'"');
            push_rep(&mut tb, b'q', pad);
            tb.extend_from_slice(b"\"\"\n\"\n");
            let tv = &tb;
            assert!(tv.len() < 64);
            assert_eq!(count_rows(tv, &opts)?, 1);
            assert_cursor_eq_parse(tv, opts)?;
        }
    }
    let pats: [&[u8]; 10] = [
        &b",\"a\"\"b\",tail\n"[..],
        b",\"a\"\"\"\"b\",tail\r\n",
        b",\"x\r\ny\",z\r\n",
        b",\"x\ry\",z\r",
        b",\"\",,\"\"\"\",end\n",
        b",ab\"cd,ef\"gh\n",
        b",\"ab\"cd,ef\n",
        b",\"line1\"\"\n\"\"line2\",ok\r\nr2a,r2b\r\n",
        b"\r\n\r\nnext,row\n",
        b",\"a,b\"\"c,d\",e,\"f\"\"g\"\n\"h\",\"i\"\n",
    ];
    for pat in pats {
        for pad in 0..68 {
            let mut b = Vec::<u8>::with_capacity(256);
            push_rep(&mut b, b'p', pad);
            b.extend_from_slice(pat);
            assert_all_entry_parity(&b, opts)?;
        }
    }
    let mut hand = Vec::<u8>::with_capacity(4096);
    let mut pad = 0;
    while pad < 64 {
        push_rep(&mut hand, b'p', pad);
        hand.extend_from_slice(b",\"s1\"\"short\",\"single_pair_over_32_bytes_0123456789\"\"abcdef\",\"m\"\"1234567890123\"\"45678901234567\"\"89\",\"0123456789abcde\"\"f0123456789abcde\"\"xyz\"\r\n");
        pad += 7;
    }
    hand.extend_from_slice(b"pre,\"");
    for _ in 0..75 {
        hand.extend_from_slice(b"abcd\"\"\n");
    }
    hand.extend_from_slice(b"tail\",post\r\n\"eof1\"\"ok\",\"eof\"\"multi\"\"tail\"");
    assert_eager_lazy_parity(&hand, opts)?;
    let mut align = Vec::<u8>::with_capacity(4096);
    for p in 0..70 {
        push_rep(&mut align, b'p', p);
        align.extend_from_slice(b",\"a\"\"b\nc\",\r\n");
        if (p % 3) == 0 {
            align.extend_from_slice(b"x,\"y\r\nz\"\r\n");
        }
        if (p % 5) == 0 {
            align.extend_from_slice(b"\"esc\"\"q\",tail\n");
        }
    }
    align.extend_from_slice(b"last,\"no_final_nl\"");
    assert_eager_lazy_parity(&align, opts)?;
    for q_at in [0, 31, 32, 63, 64, 255, 256] {
        let mut b = Vec::<u8>::with_capacity(600);
        while b.len() + 4 <= q_at {
            b.extend_from_slice(b"a,b\n");
        }
        if b.len() < q_at {
            while b.len() + 1 < q_at {
                b.push(b'x');
            }
            b.push(b',');
        }
        assert_eq!(b.len(), q_at);
        b.extend_from_slice(b"\"q\nin\nquote\",ok\n");
        for _ in 0..40 {
            b.extend_from_slice(b"1,2,3,4,5,6,7,8\n");
        }
        assert_all_entry_parity(&b, opts)?;
    }
    for split_at in [63, 255] {
        let mut b = Vec::<u8>::with_capacity(400);
        push_rep(&mut b, b'a', split_at);
        b.extend_from_slice(b"\r\nc,d\n");
        for _ in 0..10 {
            b.extend_from_slice(b"e,f\n");
        }
        assert_all_entry_parity(&b, opts)?;
    }
    let mut full = Vec::<u8>::with_capacity(400);
    while full.len() < 320 {
        full.extend_from_slice(b"12,abc,4567,z\n");
    }
    for n in 250..=300 {
        assert_all_entry_parity(&full[0..n], opts)?;
    }
    let mut c256 = Vec::<u8>::with_capacity(260);
    push_rep(&mut c256, b',', 256);
    c256.push(b'\n');
    assert_eq!(
        scan_all(
            &c256,
            &Options {
                max_field_bytes: 257,
                max_fields_per_row: 257,
                ..Options::RFC4180
            },
            &mut noop
        )?
        .fields,
        257
    );
    assert_eq!(
        scan_all_error(
            &c256,
            Options {
                max_field_bytes: 257,
                max_fields_per_row: 256,
                ..Options::RFC4180
            }
        ),
        Some(fault(Problem::TooManyFields, 1, 257))
    );
    let mut pr = Vec::<u8>::new();
    for l in [1, 63, 64, 65, 127, 128, 129, 200, 300] {
        for k in 0..l {
            pr.push(if (k % 17) == 5 { b',' } else { b'a' });
        }
        pr.push(b'\n');
    }
    pr.extend_from_slice(b"q,\"ok\"\n");
    push_rep(&mut pr, b'b', 70);
    pr.extend_from_slice(b",\"b1\"\r\n");
    push_rep(&mut pr, b'c', 150);
    pr.extend_from_slice(b",\"b2\"\n");
    let mut ds_l = DigestSink::new(FieldDecode::Raw);
    let mut cl = Cursor::new(0, 0);
    while cl.scan_row(&pr, &LAZY, &mut ds_l)?.is_some() {}
    let mut ds_0 = DigestSink::new(FieldDecode::Raw);
    let mut c0 = Cursor::new(0, 0);
    while c0.scan_row(&pr, &opts, &mut ds_0)?.is_some() {}
    let mut ds_1 = DigestSink::new(FieldDecode::Raw);
    let mut c1 = Cursor::new(0, 1);
    while c1.scan_row(&pr, &opts, &mut ds_1)?.is_some() {}
    assert_eq!(ds_l.rows, 12);
    assert_eq!(ds_l.max_line, 0);
    assert_eq!(ds_l.hash, ds_0.hash);
    assert_eq!(ds_0.hash, ds_1.hash);
    assert_eq!(c0.line, 12);
    assert_eq!(c1.line, 13);
    let mut qb = Vec::<u8>::new();
    for i in 0..80 {
        qb.extend_from_slice(b"\"a\"\"b\",\"c\nd\",");
        push_num(&mut qb, i);
        qb.extend_from_slice(b"\r\n");
    }
    assert_eq!(
        scan_all(&qb, &opts, &mut noop)?,
        ScanStats {
            rows: 80,
            fields: 240,
            line: 161
        }
    );
    assert_eq!(count_rows(&qb, &opts)?, 80);
    let mut offs: Vec<usize> = vec![];
    assert_eq!(
        index_rows_prefix(&qb, 0, 1, &opts, true, 16, 0, 0, &mut offs)?.rows,
        80
    );
    assert_eq!(offs.len(), 5);
    assert_eq!(offs[0], 0);
    let mut qlf = Vec::<u8>::new();
    for _ in 0..80 {
        qlf.extend_from_slice(b"\"a\",\"b\"\n");
    }
    let mut olf: Vec<usize> = vec![];
    assert_eq!(
        index_rows_prefix(&qlf, 0, 1, &opts, true, 16, 0, 0, &mut olf)?.rows,
        80
    );
    assert_eq!(olf, [0, 128, 256, 384, 512]);
    qlf.extend_from_slice(b"\"bad\"x,1\n");
    assert_eq!(count_rows(&qlf, &opts)?, 81);
    assert_eq!(
        count_rows_error(&qlf, STRICT),
        Some(fault(Problem::TrailingAfterQuote, 81, 646))
    );
    Ok(())
}

pub fn seeded_64_byte_quoted_straddle_and_popcount_line_parity_run(seed: u64) -> Result<()> {
    let mut t = Tape::new(seed);
    let cfg = Options {
        max_field_bytes: 4096,
        max_fields_per_row: 128,
        ..Options::RFC4180
    };
    let mut out = Vec::<u8>::with_capacity(256);
    for _ in 0..48 {
        let cap = t.uint_span(63, 129);
        let mut b = Vec::<u8>::with_capacity(512);
        for _ in 0..4 {
            for col in 0..t.uint_span(1, 5) {
                if col > 0 {
                    b.push(b',');
                }
                if t.pick(3) == 0 {
                    push_rep(&mut b, b'u', t.pick(70));
                } else {
                    b.push(b'"');
                    let target = (cap + t.pick(10)) % 140;
                    while b.len() < target || t.pick(5) != 0 {
                        let pick = t.pick(8);
                        if pick == 0 {
                            b.extend_from_slice(b"\"\"");
                        } else if pick == 1 {
                            b.extend_from_slice(b"\r\n");
                        } else if pick == 2 {
                            b.push(b'\n');
                        } else if pick == 3 {
                            b.push(b'\r');
                        } else if pick == 4 {
                            b.push(b',');
                        } else {
                            push_rep(&mut b, b'x', t.uint_span(1, 17));
                        }
                        if b.len() > 360 {
                            break;
                        }
                    }
                    b.push(b'"');
                }
            }
            b.extend_from_slice(if t.bool() { &b"\r\n"[..] } else { &b"\n"[..] });
        }
        let v = &b;
        assert_cursor_eq_parse(v, cfg)?;
        let mut final_line = 1;
        for_each_row(v, &cfg, |r, fields| {
            final_line = r.line;
            for sp in fields.iter().copied() {
                if sp.quoting == Quoting::Escaped {
                    unescape_into(v, &cfg, sp.start, sp.end, &mut out);
                    assert_eq!(&out, &ref_unescape(v, b'"', sp.start, sp.end));
                }
            }
            Ok(())
        })?;
        assert_eq!(final_line, 1 + count_newlines(v, 0, v.len()));
    }
    Ok(())
}

#[test]
fn seeded_64_byte_quoted_straddle_and_popcount_line_parity() -> Result<()> {
    for seed in 0..SEEDS {
        seeded_64_byte_quoted_straddle_and_popcount_line_parity_run(seed)?;
    }
    Ok(())
}

#[test]
fn index_rows_prefix_checkpoints_and_manual_chunked_parsing_match_whole_buffer_scans() -> Result<()>
{
    let opts = Options::RFC4180;
    let sample: &[u8] =
        b"a,b\r\n\"x\r\ny\",\"q\"\"\"\"r\"\r\n\r\n\"\"\r\n,tail,\r\"end\r\"\"\",\x00\xff\r\nlast";
    let (want_rows, want_line) = parse_all_fields(sample, opts)?;
    for split in 1..=sample.len() {
        let (gr, gl) = parse_chunked_manual(sample, split, opts)?;
        assert_eq!(gr, want_rows);
        assert_eq!(gl, want_line);
    }
    let ce: Option<Error> = parse_chunked_manual(b"\"abcdef", 3, CAP4).err();
    assert_eq!(ce, Some(fault(Problem::FieldTooLarge, 1, 1)));
    let mut b = Vec::<u8>::with_capacity(16384);
    for i in 0..40 {
        push_num(&mut b, i);
        b.extend_from_slice(b",plain_alpha,plain_beta,plain_gamma_1234567890\n");
    }
    for i in 40..80 {
        push_num(&mut b, i);
        b.extend_from_slice(if (i % 3) == 0 {
            &b",\"line1\nwith \"\"quote\"\"\nline3\",mid,end\r\n"[..]
        } else if (i % 3) == 1 {
            &b",\"simple,comma\",ok,tail\n"[..]
        } else {
            &b",unquoted_row,val,ok\n"[..]
        });
    }
    b.extend_from_slice(b"80,\"last\"\"row\",ok,eof");
    let data = &b;
    let mut truth: Vec<usize> = vec![];
    let mut cur = Cursor::new(0, 1);
    let mut spans: Vec<FieldSpan> = vec![];
    loop {
        let start = cur.at;
        if cur.next_row(data, &opts, &mut spans)?.is_none() {
            break;
        }
        truth.push(start);
    }
    assert_eq!(truth.len(), 81);
    for stride in [1, 2, 7, 16, 256] {
        let mut offs: Vec<usize> = vec![];
        let res = index_rows_prefix(data, 0, 1, &opts, true, stride, 0, 100, &mut offs)?;
        let expected_n = 80 / stride + 1;
        assert_eq!(res.rows, 81);
        assert_eq!(res.consumed, data.len());
        assert_eq!(offs.len(), expected_n);
        for k in 0..expected_n {
            assert_eq!(offs[k], 100 + truth[k * stride]);
        }
        let mut c_offs: Vec<usize> = vec![];
        let mut carry = Vec::<u8>::new();
        let mut at = 0;
        let mut done = 0;
        let mut ln = 1;
        while at < data.len() {
            let take = (data.len() - at).min(73);
            let abs = at - carry.len();
            carry.extend_from_slice(&data[at..at + take]);
            at += take;
            let cr = index_rows_prefix(
                &carry,
                0,
                ln,
                &opts,
                at >= data.len(),
                stride,
                done,
                100 + abs,
                &mut c_offs,
            )?;
            done += cr.rows;
            ln = cr.line;
            carry.drain(..cr.consumed);
        }
        assert_eq!(done, 81);
        assert_eq!(c_offs, offs);
    }
    Ok(())
}

#[test]
fn count_rows_advances_its_lazy_line_anchor_linearly_with_zero_heap_allocation() -> Result<()> {
    let opts = Options {
        max_fields_per_row: 65,
        ..Options::RFC4180
    };
    let mut row_buf = Vec::<u8>::with_capacity(65);
    push_rep(&mut row_buf, b',', 64);
    row_buf.push(b'\n');
    let row = &row_buf;
    let n_rows = 12_000;
    let base_len = n_rows * 65;
    let mut b = Vec::<u8>::with_capacity(base_len + 160);
    for _ in 0..n_rows {
        b.extend_from_slice(row);
    }
    {
        assert_eq!(count_rows_linear_budget(&b, opts)?, n_rows);
        assert_eq!(scan_all_noop_budget(&b[0..6500], opts)?.rows, 100);
        assert_eq!(
            scan_all_noop_budget(b"\"a\"\"b\",c\n1,2\r\n", Options::RFC4180)?.rows,
            2
        );
    }
    b.extend_from_slice(b"a,\"unclosed\n");
    {
        assert_eq!(
            count_rows_error(&b, opts),
            Some(fault(Problem::UnclosedQuote, n_rows + 1, base_len + 3))
        );
    }
    b.truncate(base_len);
    b.push(b'"');
    push_rep(&mut b, b'a', 62);
    {
        assert_eq!(
            count_rows_error(&b, opts),
            Some(fault(Problem::UnclosedQuote, n_rows + 1, base_len + 1))
        );
    }
    b.truncate(base_len);
    push_rep(&mut b, b',', 65);
    b.push(b'\n');
    push_rep(&mut b, b'x', 64);
    {
        assert_eq!(
            count_rows_error(&b, opts),
            Some(fault(Problem::TooManyFields, n_rows + 1, base_len + 66))
        );
    }
    let mut mix = Vec::<u8>::with_capacity(512);
    mix.extend_from_slice(row);
    mix.extend_from_slice(b"a,b\r\n\"m\nn\r\np\",c\r");
    push_rep(&mut mix, b'q', 70);
    mix.push(b'\n');
    mix.extend_from_slice(row);
    mix.extend_from_slice(b"ok,1\r\n");
    let bad_at = mix.len();
    push_rep(&mut mix, b',', 65);
    mix.push(b'\n');
    assert_counters_match_scan(&mix, opts);
    assert_eq!(
        count_rows_error(&mix, opts),
        Some(fault(Problem::TooManyFields, 9, bad_at + 66))
    );
    // One clean 64-byte block arms qfree so the 256-byte burst starts at base=64 (lf2 covers 192..255).
    // Row 3 starts at byte 205 (1-based offset 206); 330 bytes fit max_field_bytes=330 while 331 fail.
    let cap_opts = Options {
        max_field_bytes: 330,
        max_fields_per_row: 1024,
        ..Options::RFC4180
    };
    let mut ok_buf = Vec::<u8>::new();
    push_rep(&mut ok_buf, b'a', 63);
    ok_buf.push(b'\n');
    push_rep(&mut ok_buf, b'a', 140);
    ok_buf.push(b'\n');
    push_rep(&mut ok_buf, b'b', 330);
    assert_eq!(count_rows(&ok_buf, &cap_opts)?, 3);
    ok_buf.push(b'b');
    assert_eq!(
        count_rows_error(&ok_buf, cap_opts),
        Some(fault(Problem::FieldTooLarge, 3, 206))
    );
    Ok(())
}
