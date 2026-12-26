//! Ported from `pkg/csv/stream_tests.blood`.
use super::csv_tests::*;
use super::support::*;

pub fn rec_eq(a: &RecSink, b: &RecSink) -> bool {
    !a.field_count_mismatch
        && !b.field_count_mismatch
        && a.cur_fields.is_empty()
        && b.cur_fields.is_empty()
        && a.rows == b.rows
        && a.quotings == b.quotings
        && a.row_lines == b.row_lines
}

pub fn assert_obs_track(s: &RecSink, track: LineTrack, want_fields: usize, want_rows: usize) {
    assert_eq!(s.opts_mismatch, 0);
    assert_eq!(s.on_field_calls, want_fields);
    assert_eq!(s.on_row_calls, want_rows);
    if matches!(track, LineTrack::On) {
        assert_eq!(s.seen_track_true, want_fields);
        assert_eq!(s.seen_track_false, 0);
    } else {
        assert_eq!(s.seen_track_false, want_fields);
        assert_eq!(s.seen_track_true, 0);
    }
}

pub fn oracle_scan(
    data: &[u8],
    opts: Options,
    decode: FieldDecode,
) -> Result<(ScanStats, RecSink)> {
    let mut sink = rec_sink_new(matches!(decode, FieldDecode::Unescape));
    let st = scan_all(data, &opts, &mut sink)?;
    Ok((st, sink))
}

pub fn drain_next_rows(
    r: &mut StreamReader,
    spans: &mut Vec<FieldSpan>,
    sink: &mut RecSink,
    sc: &mut Vec<u8>,
    opts: Options,
    decode: FieldDecode,
) -> Result<(usize, usize, bool)> {
    let do_unescape = matches!(decode, FieldDecode::Unescape);
    let mut rows = 0;
    let mut fields = 0;
    loop {
        match r.next_row(spans)? {
            StreamStep::Row(row) => {
                let view = r.buffer();
                for sp in spans.iter().copied() {
                    if do_unescape && sp.quoting == Quoting::Escaped {
                        unescape_into(view, &opts, sp.start, sp.end, sc);
                        sink.on_field(sc, &opts, sp)
                    } else {
                        sink.on_field(&view[sp.start..sp.end], &opts, sp)
                    }
                }
                FieldSink::on_row(sink, row);
                rows += 1;
                fields += row.fields;
            }
            StreamStep::NeedMore => return Ok((rows, fields, false)),
            StreamStep::Eof => return Ok((rows, fields, true)),
        }
    }
}

pub fn stream_pull_next_row(
    data: &[u8],
    chunk_sz: usize,
    opts: Options,
    decode: FieldDecode,
) -> Result<(ScanStats, RecSink)> {
    let mut r = StreamReader::new(opts);
    let mut spans: Vec<FieldSpan> = vec![];
    let mut sink = rec_sink_new(matches!(decode, FieldDecode::Unescape));
    let mut sc = Vec::<u8>::new();
    let mut pos = 0;
    let mut rows = 0;
    let mut fields = 0;
    loop {
        if pos < data.len() {
            let take = (data.len() - pos).min(chunk_sz);
            r.feed(&data[pos..pos + take]);
            pos += take;
        } else {
            r.finish();
        }
        let (dr, df, eof) = drain_next_rows(&mut r, &mut spans, &mut sink, &mut sc, opts, decode)?;
        rows += dr;
        fields += df;
        if eof {
            assert_eq!(r.consumed_bytes(), data.len());
            assert_eq!(r.buffered_bytes(), 0);
            return Ok((
                ScanStats {
                    rows,
                    fields,
                    line: r.line(),
                },
                sink,
            ));
        }
    }
}

pub fn stream_pull_scan_row(
    data: &[u8],
    chunk_sz: usize,
    opts: Options,
    decode: FieldDecode,
) -> Result<(ScanStats, RecSink)> {
    let mut r = StreamReader::new(opts);
    let mut sink = rec_sink_new(matches!(decode, FieldDecode::Unescape));
    let mut pos = 0;
    let mut rows = 0;
    let mut fields = 0;
    loop {
        if pos < data.len() {
            let take = (data.len() - pos).min(chunk_sz);
            r.feed(&data[pos..pos + take]);
            pos += take;
        } else {
            r.finish();
        }
        loop {
            match r.scan_row(&mut sink)? {
                StreamStep::Row(row) => {
                    rows += 1;
                    fields += row.fields;
                }
                StreamStep::NeedMore => break,
                StreamStep::Eof => {
                    assert_eq!(r.consumed_bytes(), data.len());
                    assert_eq!(r.buffered_bytes(), 0);
                    return Ok((
                        ScanStats {
                            rows,
                            fields,
                            line: r.line(),
                        },
                        sink,
                    ));
                }
            }
        }
    }
}

pub fn stream_push_feed_sink(
    data: &[u8],
    chunk_sz: usize,
    opts: Options,
    decode: FieldDecode,
) -> Result<(ScanStats, RecSink)> {
    let mut r = StreamReader::new(opts);
    let mut sink = rec_sink_new(matches!(decode, FieldDecode::Unescape));
    let mut pos = 0;
    let mut rows = 0;
    let mut fields = 0;
    while pos < data.len() {
        let take = (data.len() - pos).min(chunk_sz);
        let st = r.feed_sink(&data[pos..pos + take], &mut sink)?;
        rows += st.rows;
        fields += st.fields;
        pos += take;
    }
    let fin = r.finish_sink(&mut sink)?;
    rows += fin.rows;
    fields += fin.fields;
    assert!(r.is_finished());
    assert_eq!(r.consumed_bytes(), data.len());
    assert_eq!(r.buffered_bytes(), 0);
    Ok((
        ScanStats {
            rows,
            fields,
            line: fin.line,
        },
        sink,
    ))
}

pub fn stream_count_chunks(data: &[u8], chunk_sz: usize, opts: Options) -> Result<(usize, usize)> {
    let mut r = StreamReader::new(opts);
    let mut at = 0;
    let mut n = 0;
    while at < data.len() {
        let end = data.len().min(at + chunk_sz);
        n += r.feed_count(&data[at..end])?;
        at = end;
    }
    n += r.finish_count()?;
    assert_eq!(r.consumed_bytes(), data.len());
    Ok((n, r.line()))
}

pub fn assert_stream_parity_sizes(data: &[u8], opts: Options, sizes: &[usize]) -> Result<()> {
    let (want_u, rec_u) = oracle_scan(data, opts, FieldDecode::Unescape)?;
    let (want_r, rec_r) = oracle_scan(data, opts, FieldDecode::Raw)?;
    for sz in sizes.iter().copied() {
        let (s1, r1) = stream_pull_next_row(data, sz, opts, FieldDecode::Unescape)?;
        assert_eq!(s1, want_u);
        assert!(rec_eq(&r1, &rec_u));
        let (s2, r2) = stream_pull_scan_row(data, sz, opts, FieldDecode::Unescape)?;
        assert_eq!(s2, want_u);
        assert!(rec_eq(&r2, &rec_u));
        let (s3, r3) = stream_push_feed_sink(data, sz, opts, FieldDecode::Unescape)?;
        assert_eq!(s3, want_u);
        assert!(rec_eq(&r3, &rec_u));
        let (s4, r4) = stream_push_feed_sink(data, sz, opts, FieldDecode::Raw)?;
        assert_eq!(s4, want_r);
        assert!(rec_eq(&r4, &rec_r));
    }
    Ok(())
}

pub fn assert_all_stream_parity(data: &[u8], opts: Options) -> Result<()> {
    assert_stream_parity_sizes(data, opts, &[1, 2, 3, 7, 16, 31, 64, 1024])?;
    Ok(())
}

pub fn assert_two_chunk_parity(
    data: &[u8],
    opts: Options,
    pull: RowPull,
) -> Result<(ScanStats, usize)> {
    let also_next_row = matches!(pull, RowPull::AlsoNextRow);
    let (want, want_rec) = oracle_scan(data, opts, FieldDecode::Unescape)?;
    let mut spans: Vec<FieldSpan> = vec![];
    let mut sc = Vec::<u8>::new();
    let mut checked = 0;
    for cut in 0..=data.len() {
        let mut r = StreamReader::new(opts);
        let mut s = rec_sink_new(true);
        let p1 = r.feed_sink(&data[0..cut], &mut s)?;
        assert_eq!(s.cur_fields.len(), 0);
        let p2 = r.feed_sink(&data[cut..data.len()], &mut s)?;
        let p3 = r.finish_sink(&mut s)?;
        assert_eq!(p1.rows + p2.rows + p3.rows, want.rows);
        assert_eq!(p1.fields + p2.fields + p3.fields, want.fields);
        assert_eq!(p3.line, want.line);
        assert_eq!(r.consumed_bytes(), data.len());
        assert_eq!(r.buffered_bytes(), 0);
        assert!(rec_eq(&s, &want_rec));
        if also_next_row {
            let mut rn = StreamReader::new(opts);
            let mut sn = rec_sink_new(true);
            rn.feed(&data[0..cut]);
            let (_, _, e1) = drain_next_rows(
                &mut rn,
                &mut spans,
                &mut sn,
                &mut sc,
                opts,
                FieldDecode::Unescape,
            )?;
            assert!(!e1);
            rn.feed(&data[cut..data.len()]);
            rn.finish();
            let (_, _, e2) = drain_next_rows(
                &mut rn,
                &mut spans,
                &mut sn,
                &mut sc,
                opts,
                FieldDecode::Unescape,
            )?;
            assert!(e2);
            assert_eq!(rn.line(), want.line);
            assert!(rec_eq(&sn, &want_rec));
        }
        checked += 1;
    }
    Ok((want, checked))
}

pub fn capture_pull_err(data: &[u8], sz: usize, opts: Options) -> Option<Error> {
    stream_pull_next_row(data, sz, opts, FieldDecode::Raw).err()
}

pub fn capture_push_err(data: &[u8], sz: usize, opts: Options) -> Option<Error> {
    stream_push_feed_sink(data, sz, opts, FieldDecode::Raw).err()
}

pub fn capture_feed_err(r: &mut StreamReader, chunk: &[u8], s: &mut RecSink) -> Option<Error> {
    r.feed_sink(chunk, s).err()
}

pub fn capture_count_err(r: &mut StreamReader, chunk: &[u8]) -> Option<Error> {
    r.feed_count(chunk).err()
}

pub fn capture_scan_err(r: &mut StreamReader, s: &mut RecSink) -> Option<Error> {
    r.scan_row(s).err()
}

pub fn capture_finish_err(r: &mut StreamReader, s: &mut RecSink) -> Option<Error> {
    r.finish_sink(s).err()
}

pub fn step_plain_parity(
    rp: &mut StreamReader,
    sp: &mut ProjSink,
    rf: &mut StreamReader,
    sf: &mut ProjSink,
    data: &[u8],
    pos: usize,
    take: usize,
) -> Result<()> {
    let chunk = &data[pos..pos + take];
    sp.chunk_raw.clear();
    let prev = sp.plain_rows;
    assert_eq!(rp.feed_projected(chunk, sp)?, rf.feed_sink(chunk, sf)?);
    assert_eq!(rp.consumed_bytes(), rf.consumed_bytes());
    assert_eq!(rp.buffered_bytes(), rf.buffered_bytes());
    assert_eq!(rp.line(), rf.line());
    if sp.plain_rows > prev {
        let end = rp.consumed_bytes();
        let rl = sp.chunk_raw.len();
        assert!(rl > 0);
        assert!(rl <= end);
        assert_eq!(&sp.chunk_raw, &data[end - rl..end]);
    } else {
        assert_eq!(sp.chunk_raw.len(), 0);
    }
    Ok(())
}

pub fn finish_plain_parity(
    rp: &mut StreamReader,
    sp: &mut ProjSink,
    rf: &mut StreamReader,
    sf: &mut ProjSink,
    total_len: usize,
) -> Result<()> {
    assert_eq!(rp.feed_projected(b"", sp)?, rf.feed_sink(b"", sf)?);
    assert_eq!(rp.finish_sink(sp)?, rf.finish_sink(sf)?);
    assert_eq!(rp.finish_sink(sp)?, rf.finish_sink(sf)?);
    assert!(rp.is_finished());
    assert!(rf.is_finished());
    assert_eq!(rp.consumed_bytes(), total_len);
    assert_eq!(rf.consumed_bytes(), total_len);
    assert_eq!(rp.buffered_bytes(), 0);
    assert_eq!(rf.buffered_bytes(), 0);
    assert!(!sp.bad);
    assert!(!sf.bad);
    assert_eq!(sp.rows, sf.rows);
    assert_eq!(sp.field_rows, sf.field_rows);
    assert_eq!(sp.field_cols, sf.field_cols);
    assert_eq!(sp.fields, sf.fields);
    assert_eq!(sp.plain_rows + sp.fallback_rows, sp.rows.len());
    assert_eq!(sf.plain_rows, 0);
    Ok(())
}

pub fn check_plain_chunks(
    data: &[u8],
    sz: usize,
    opts: Options,
    cols: Cols,
    route: ProjRoute,
) -> Result<(usize, usize, usize)> {
    let mut rp = StreamReader::new(opts);
    let mut rf = StreamReader::new(opts);
    let mut sp = proj_sink(route, cols, FieldLog::Record);
    let mut sf = proj_sink(route, cols, FieldLog::Record);
    let mut pos = 0;
    while pos < data.len() {
        let take = (data.len() - pos).min(sz);
        step_plain_parity(&mut rp, &mut sp, &mut rf, &mut sf, data, pos, take)?;
        pos += take;
    }
    finish_plain_parity(&mut rp, &mut sp, &mut rf, &mut sf, data.len())?;
    Ok((sp.plain_rows, sp.fallback_rows, sp.rows.len()))
}

pub fn capture_plain_and_sink_err(data: &[u8], opts: Options) -> (Option<Error>, Option<Error>) {
    let mut rp = StreamReader::new(opts);
    let mut sp = proj_sink(ProjRoute::Plain, Cols::All, FieldLog::Record);
    let ep: Option<Error> = (|| -> Result<()> {
        let _ = rp.feed_projected(data, &mut sp)?;
        let _ = rp.finish_sink(&mut sp)?;
        Ok(())
    })()
    .err();
    let mut rf = StreamReader::new(opts);
    let mut sf = proj_sink(ProjRoute::Plain, Cols::All, FieldLog::Record);
    let ef: Option<Error> = (|| -> Result<()> {
        let _ = rf.feed_sink(data, &mut sf)?;
        let _ = rf.finish_sink(&mut sf)?;
        Ok(())
    })()
    .err();
    (ep, ef)
}

pub fn build_boundary_stream() -> Vec<u8> {
    let mut data = Vec::<u8>::with_capacity(8192);
    for pad in 58..=70 {
        push_rep(&mut data, b'p', pad);
        data.extend_from_slice(b",\"");
        for j in 0..pad {
            if j == pad / 2 {
                data.extend_from_slice(b"\"\"\r\n");
            } else {
                data.push(b'q');
            }
        }
        data.extend_from_slice(b"\",end\r\n");
    }
    push_rep(&mut data, b'A', 300);
    data.extend_from_slice(b",\"");
    for m in 0..300 {
        if m == 63 {
            data.extend_from_slice(b"\r\n");
        } else if m == 127 {
            data.extend_from_slice(b"\"\"");
        } else if m == 191 {
            data.push(b'\r');
        } else {
            data.push(b'B');
        }
    }
    data.extend_from_slice(b"\",z\n");
    for c in 0..90 {
        if c > 0 {
            data.push(b',');
        }
        if (c % 5) == 0 {
            data.extend_from_slice(b"\"v\"\"");
            push_num(&mut data, c);
            data.push(b'"');
        } else {
            push_num(&mut data, c);
        }
    }
    data.extend_from_slice(b"\n\n\"narrow\",\"esc\"\"1\"\r\n");
    for c in 0..90 {
        if c > 0 {
            data.push(b',');
        }
        data.push(b'w');
        push_num(&mut data, c);
    }
    data.push(b'\n');
    data
}

pub fn stream_1byte_budget(
    data: &[u8],
    opts: Options,
) -> Result<(ScanStats, RecSink, ScanStats, RecSink)> {
    let (sp, rp) = stream_pull_next_row(data, 1, opts, FieldDecode::Unescape)?;
    let (sf, rf) = stream_push_feed_sink(data, 1, opts, FieldDecode::Unescape)?;
    Ok((sp, rp, sf, rf))
}

pub fn feed_amortized_budget(
    raw: &[u8],
    row_ends: &[usize],
    opts: Options,
) -> Result<(bool, bool, usize)> {
    let mut r = StreamReader::new(opts);
    let mut spans: Vec<FieldSpan> = vec![];
    let mut fed = 8192;
    r.feed(&raw[0..fed]);
    let mut seen = 0;
    let mut saw_deferred = false;
    let mut saw_nonempty = false;
    while fed < raw.len() {
        for _ in 0..4 {
            match r.next_row(&mut spans)? {
                StreamStep::Row(row) => {
                    assert_eq!(row.fields, 3);
                    assert_eq!(row.line, seen + 2);
                    assert_eq!(r.consumed_bytes(), row_ends[seen]);
                    let buf = r.buffer();
                    let e0 = format!("{seen}");
                    let e1 = if (seen & 1) == 0 {
                        format!("v\"\",{}", seen % 17)
                    } else {
                        format!("val,{}", seen % 17)
                    };
                    assert_eq!(&buf[spans[0].start..spans[0].end], e0.as_bytes());
                    assert_eq!(&buf[spans[1].start..spans[1].end], e1.as_bytes());
                    assert_eq!(&buf[spans[2].start..spans[2].end], b"ok");
                    seen += 1;
                }
                StreamStep::NeedMore => break,
                StreamStep::Eof => {
                    panic!("not reached");
                }
            }
        }
        let step = (raw.len() - fed).min(47);
        let bl = r.buffer().len();
        let bu = r.buffered_bytes();
        r.feed(&raw[fed..fed + step]);
        fed += step;
        assert_eq!(r.buffered_bytes(), bu + step);
        if r.buffer().len() > r.buffered_bytes() {
            saw_deferred = true;
        }
        if r.buffer().len() < bl + step && bu > 0 {
            saw_nonempty = true;
        }
    }
    while let StreamStep::Row(row) = r.next_row(&mut spans)? {
        assert_eq!(row.fields, 3);
        assert_eq!(row.line, seen + 2);
        assert_eq!(r.consumed_bytes(), row_ends[seen]);
        seen += 1;
    }
    assert_eq!(r.consumed_bytes(), raw.len());
    assert_eq!(r.buffered_bytes(), 0);
    assert!(!r.buffer().is_empty());
    r.feed(b"");
    assert_eq!(r.buffer().len(), 0);
    assert_eq!(r.consumed_bytes(), raw.len());
    r.finish();
    assert!(matches!(r.next_row(&mut spans)?, StreamStep::Eof));
    Ok((saw_deferred, saw_nonempty, seen))
}

pub const STREAM_ERR_CASES: [(&str, &[u8], Options, Error); 7] = [
    (
        "unclosed_ml",
        b"a,b\nc,\"unclosed\nline3",
        Options { ..Options::RFC4180 },
        fault(Problem::UnclosedQuote, 2, 7),
    ),
    (
        "bare_crlf",
        b"row1,ok\r\nrow2,ba\"re,x\n",
        STRICT,
        fault(Problem::BareQuote, 2, 17),
    ),
    (
        "trail_row2",
        b"r1,r2\n\"q1\"trail,x\n",
        STRICT,
        fault(Problem::TrailingAfterQuote, 2, 11),
    ),
    (
        "field_plain",
        b"ok,12345\nnext,123456\n",
        Options {
            max_field_bytes: 5,
            ..Options::RFC4180
        },
        fault(Problem::FieldTooLarge, 2, 15),
    ),
    (
        "field_unclosed",
        b"ok\n\"123456\n",
        Options {
            max_field_bytes: 5,
            ..Options::RFC4180
        },
        fault(Problem::FieldTooLarge, 2, 4),
    ),
    (
        "field_lenient_trail",
        b"ok\n\"1234\"x\n",
        Options {
            max_field_bytes: 5,
            ..Options::RFC4180
        },
        fault(Problem::FieldTooLarge, 2, 4),
    ),
    (
        "too_many_cols",
        b"a,b\nc,d,e\n",
        Options {
            max_fields_per_row: 2,
            ..Options::RFC4180
        },
        fault(Problem::TooManyFields, 2, 9),
    ),
];

// Parity, atomicity, errors, owned pulls, and comments
#[test]
fn streamreader_matches_scan_all_across_chunk_sizes_dialects_escapes_and_raw_bytes() -> Result<()> {
    let opts = Options::RFC4180;
    let mut tricky = Vec::<u8>::new();
    tricky.extend_from_slice(b"id,name,note,tags\r\n1,\"Smith, Alice\",\"line1\r\nline2\nline3\rline4\",\"a\"\"b\"\"\"\"c\"\r\n\n\r\n\r2,\"\",,\"\"\"\"\n");
    tricky.extend_from_slice("3,café,日本語,\"🚀,🔥\n\"\"quoted\"\"\"\r\n4,bare_cr_row,val\r5,after_bare_cr,\"\"\"\"\"\"\r\n6,trailing,empty,\n7,no_final_newline,\"end\"\"quote\"".as_bytes());
    assert_all_stream_parity(&tricky, opts)?;
    assert_all_stream_parity(&tricky, STRICT)?;
    assert_all_stream_parity(
        b"a\tb\tc\r\n1\t\"x\ty\r\nz\"\t\"p\"\"q\"\n\r\n2\t\tlast",
        Options::TSV,
    )?;
    assert_all_stream_parity(b"h1;h2;h3\r\n'a;b';'c''d\ne';plain\r\n'';;", SEMI_SQ)?;
    assert_all_stream_parity(b"a\"b,c\"d\"e\r\n\"f\"g,h\n\"i\"\"j\"k,l", opts)?;
    assert_all_stream_parity(b"a,\x00\xff\xfe,\"\x00\"\"\x80\"\r\n\xc3\x28", opts)?;
    let mut e1 = StreamReader::new(opts);
    let mut sp: Vec<FieldSpan> = vec![];
    let mut ns = NoopSink {};
    assert!(matches!(e1.next_row(&mut sp)?, StreamStep::NeedMore));
    e1.feed(b"");
    assert!(matches!(e1.next_row(&mut sp)?, StreamStep::NeedMore));
    e1.finish();
    assert!(matches!(e1.next_row(&mut sp)?, StreamStep::Eof));
    assert!(matches!(e1.next_row(&mut sp)?, StreamStep::Eof));
    assert_eq!(e1.line(), 1);
    assert_eq!(e1.consumed_bytes(), 0);
    let mut e2 = StreamReader::new(opts);
    assert_eq!(
        e2.finish_sink(&mut ns)?,
        ScanStats {
            rows: 0,
            fields: 0,
            line: 1
        }
    );
    assert_eq!(
        e2.finish_sink(&mut ns)?,
        ScanStats {
            rows: 0,
            fields: 0,
            line: 1
        }
    );
    assert_all_stream_parity(
        b"\"\"\n\"\",,\"\"\r\n",
        Options {
            max_field_bytes: 0,
            ..Options::RFC4180
        },
    )?;
    assert_all_stream_parity(
        b"a,\"b\"\"c\",d\r\n1,2,3\n",
        Options {
            max_field_bytes: usize::MAX,
            ..Options::RFC4180
        },
    )?;
    assert_all_stream_parity(
        b"\n\r\n\r",
        Options {
            max_fields_per_row: 0,
            ..Options::RFC4180
        },
    )?;
    let mut big = Vec::<u8>::with_capacity(12000);
    for col in 0..80 {
        if col > 0 {
            big.push(b',');
        }
        big.push(b'c');
        push_num(&mut big, col);
    }
    big.extend_from_slice(b"\r\n\"head\"\"");
    for k in 0..5000 {
        big.extend_from_slice(if (k % 137) == 0 {
            &b"\"\""[..]
        } else {
            &b"x"[..]
        });
    }
    big.extend_from_slice(b"\",tail\nshort,row");
    assert_all_stream_parity(&big, opts)?;
    let (cw, _) = assert_two_chunk_parity(
        b"a;'';b\r'c;d';'e''f'\r\n'g\r\nh\n#i';;\n\r\n'j'''",
        SEMI_SQ_STRICT,
        RowPull::ScanOnly,
    )?;
    assert_eq!(
        cw,
        ScanStats {
            rows: 5,
            fields: 9,
            line: 7
        }
    );
    let (_, n1) = assert_two_chunk_parity(
        b"a\r\nb",
        Options {
            delimiter: b'\n',
            ..Options::RFC4180
        },
        RowPull::ScanOnly,
    )?;
    let (_, n2) = assert_two_chunk_parity(
        b"a\r\nb",
        Options {
            quote: b'\n',
            ..Options::RFC4180
        },
        RowPull::ScanOnly,
    )?;
    assert_eq!(n1 + n2, 10);
    Ok(())
}

pub fn streamreader_matches_scan_all_on_seeded_multi_block_buffers_and_random_splits_run(
    seed: u64,
) -> Result<()> {
    let mut t = Tape::new(seed);
    let configs: [Options; 4] = [Options::RFC4180, STRICT, Options::TSV, SEMI_SQ_STRICT];
    for _ in 0..20 {
        let opts = configs[t.pick(configs.len())];
        let mut b = Vec::<u8>::with_capacity(1536);
        for ri in 0..t.uint_span(1, 28) {
            for c in 0..t.pick(7) {
                if c > 0 {
                    b.push(opts.delimiter);
                }
                let k = t.pick(5);
                if k == 0 {
                    for j in 0..t.pick(18) {
                        b.push(b'a' + ((j + ri) % 26) as u8);
                    }
                } else if k == 1 {
                    b.push(opts.quote);
                    b.push(b'q');
                    b.push(opts.delimiter);
                    if t.bool() {
                        b.push(opts.quote);
                        b.push(opts.quote);
                    }
                    if t.bool() {
                        b.extend_from_slice(b"\r\n");
                    }
                    b.extend_from_slice(b"end");
                    b.push(opts.quote);
                } else if k == 2 {
                    b.push(opts.quote);
                    b.push(opts.quote);
                } else if k == 3 {
                    b.extend_from_slice(b"\x00\xff\x80x");
                } else {
                    b.extend_from_slice(b"v_");
                    push_num(&mut b, ri);
                }
            }
            let nl = t.pick(3);
            b.extend_from_slice(if nl == 0 {
                &b"\n"[..]
            } else if nl == 1 {
                &b"\r\n"[..]
            } else {
                &b"\r"[..]
            });
        }
        if t.bool() {
            b.extend_from_slice(b"last");
        }
        let v = &b;
        let (want, _) = oracle_scan(v, opts, FieldDecode::Unescape)?;
        assert_stream_parity_sizes(v, opts, &[1, t.uint_span(2, 19), 64, 1.max(v.len())])?;
        let mut rc = StreamReader::new(opts);
        let mut at = 0;
        let mut cnt = 0;
        while at < v.len() {
            let step = (v.len() - at).min(t.uint_span(1, 37));
            cnt += rc.feed_count(&v[at..at + step])?;
            at += step;
        }
        assert_eq!(cnt + rc.finish_count()?, want.rows);
        assert_eq!(rc.consumed_bytes(), v.len());
        assert_eq!(rc.line(), want.line);
    }
    Ok(())
}

#[test]
fn streamreader_matches_scan_all_on_seeded_multi_block_buffers_and_random_splits() -> Result<()> {
    for seed in 0..SEEDS {
        streamreader_matches_scan_all_on_seeded_multi_block_buffers_and_random_splits_run(seed)?;
    }
    Ok(())
}

#[test]
fn streamreader_emits_zero_premature_callbacks_and_handles_surgical_splits_and_interleaving()
-> Result<()> {
    let opts = Options::RFC4180;
    let mut r1 = StreamReader::new(opts);
    let mut s1 = rec_sink_new(true);
    assert_eq!(
        r1.feed_sink(b"alpha,beta,\"gamma", &mut s1)?,
        ScanStats {
            rows: 0,
            fields: 0,
            line: 1
        }
    );
    assert_eq!(s1.on_field_calls, 0);
    assert_eq!(s1.on_row_calls, 0);
    assert_eq!(r1.buffered_bytes(), 17);
    assert_eq!(
        r1.feed_sink(b"\"\"delta\"\n", &mut s1)?,
        ScanStats {
            rows: 1,
            fields: 3,
            line: 2
        }
    );
    assert_eq!(s1.on_field_calls, 3);
    assert_eq!(s1.on_row_calls, 1);
    assert_eq!(r1.buffered_bytes(), 0);
    let mut r2 = StreamReader::new(opts);
    let mut s2 = rec_sink_new(true);
    r2.feed(b"alpha,beta,\"gamma");
    assert!(matches!(r2.scan_row(&mut s2)?, StreamStep::NeedMore));
    assert_eq!(s2.on_field_calls, 0);
    assert_eq!(s2.on_row_calls, 0);
    r2.feed(b"\"\"delta\"\n");
    assert!(matches!(r2.scan_row(&mut s2)?, StreamStep::Row(_)));
    assert_eq!(s2.on_field_calls, 3);
    assert_eq!(s2.on_row_calls, 1);
    assert!(matches!(r2.scan_row(&mut s2)?, StreamStep::NeedMore));
    r2.finish();
    assert!(matches!(r2.scan_row(&mut s2)?, StreamStep::Eof));
    let _ = assert_two_chunk_parity(
        b"a,b\r\n\"c\"\"d\",e\r\r\n\"f\r\ng\"\r\"h\"\"i\"",
        opts,
        RowPull::AlsoNextRow,
    )?;
    let mut ri = StreamReader::new(opts);
    let mut si = rec_sink_new(true);
    let mut spans: Vec<FieldSpan> = vec![];
    ri.feed(b"a,b\n1,2\r\n\"hel");
    ri.feed(b"lo\nwor");
    let d1 = ri.drain_sink(&mut si)?;
    assert_eq!(d1.rows, 2);
    assert_eq!(d1.fields, 4);
    assert_eq!(ri.line(), 3);
    assert_eq!(si.rows.len(), 2);
    assert_eq!(ri.buffered_bytes(), 10);
    ri.feed(b"ld\",3\r\n4,5");
    let StreamStep::Row(row) = ri.next_row(&mut spans)? else {
        panic!("not reached");
    };
    assert_eq!(row.fields, 2);
    assert_eq!(row.line, 5);
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].quoting, Quoting::Quoted);
    assert!(matches!(ri.next_row(&mut spans)?, StreamStep::NeedMore));
    let d2 = ri.feed_sink(b",6\n7,8", &mut si)?;
    let d3 = ri.finish_sink(&mut si)?;
    assert_eq!(
        d2,
        ScanStats {
            rows: 1,
            fields: 3,
            line: 6
        }
    );
    assert_eq!(
        d3,
        ScanStats {
            rows: 1,
            fields: 2,
            line: 6
        }
    );
    assert_eq!(si.rows.len(), 4);
    let mut rm = StreamReader::new(opts);
    let mut body = rec_sink_new(true);
    rm.feed(b"h1,h2,h3\r\n1,\"a,b\",");
    assert!(matches!(rm.next_row(&mut spans)?, StreamStep::Row(_)));
    assert_eq!(spans.len(), 3);
    assert_eq!(rm.line(), 2);
    let m1 = rm.drain_sink(&mut body)?;
    let m2 = rm.feed_sink(b"\"c\"\"d\"\n2,e,f\r\n3,g,h", &mut body)?;
    let m3 = rm.finish_sink(&mut body)?;
    assert_eq!(m1.rows + m2.rows + m3.rows, 3);
    assert_eq!(m1.fields + m2.fields + m3.fields, 9);
    assert_eq!(m3.line, 4);
    assert_eq!(body.row_lines[0], 3);
    assert_eq!(body.row_lines[2], 4);
    let mut cur = Cursor::new(0, 1);
    let cerr: Option<Error> = cur.next_row(b"first,\"open", &opts, &mut spans).err();
    assert_eq!(cerr, Some(fault(Problem::UnclosedQuote, 1, 7)));
    assert_eq!(spans.len(), 0);
    assert_eq!(cur.at, 0);
    Ok(())
}

#[test]
fn streamreader_preserves_exact_error_variants_and_global_coordinates_across_chunk_sizes_and_splits()
-> Result<()> {
    for (label, data, opts, want) in STREAM_ERR_CASES {
        let w: Option<Error> = Some(want);
        assert!(scan_all_error(data, opts) == w, "{label}: whole");
        for sz in [1, 2, 3, 7, 64] {
            assert!(
                capture_pull_err(data, sz, opts) == w,
                "{label}: pull sz={sz}"
            );
            assert!(
                capture_push_err(data, sz, opts) == w,
                "{label}: push sz={sz}"
            );
        }
    }
    let mut noop = NoopSink {};
    let mut s = rec_sink_new(false);
    let mut r = StreamReader::new(Options {
        max_field_bytes: 5,
        ..Options::RFC4180
    });
    let _ = r.feed_sink(b"ok\n\"12345", &mut noop)?;
    assert_eq!(
        capture_feed_err(&mut r, b"6", &mut s),
        Some(fault(Problem::FieldTooLarge, 2, 4))
    );
    let dq_opts = Options {
        delimiter: b';',
        quote: b'\'',
        max_field_bytes: 4,
        ..Options::RFC4180
    };
    let dq: &[u8] = b"ok\r\n'abcd''";
    for cut in 5..dq.len() {
        let mut rd = StreamReader::new(dq_opts);
        let _ = rd.feed_sink(&dq[0..cut], &mut noop)?;
        assert_eq!(
            capture_feed_err(&mut rd, &dq[cut..dq.len()], &mut s),
            Some(fault(Problem::FieldTooLarge, 2, 5))
        );
    }
    let inp: &[u8] = b"a,b\n\"multi\nline\",c\nok,\"quoted\"bad\n";
    let mut rn = StreamReader::new(STRICT_LAZY);
    let mut spans: Vec<FieldSpan> = vec![];
    rn.feed(&inp[0..19]);
    assert!(matches!(
        rn.next_row(&mut spans)?,
        StreamStep::Row(Row {
            fields: 2,
            line: 2,
            ..
        })
    ));
    assert!(matches!(
        rn.next_row(&mut spans)?,
        StreamStep::Row(Row {
            fields: 2,
            line: 4,
            ..
        })
    ));
    rn.feed(&inp[19..inp.len()]);
    rn.finish();
    let ne: Option<Error> = rn.next_row(&mut spans).err();
    assert_eq!(ne, scan_all_error(inp, STRICT));
    assert_eq!(ne, Some(fault(Problem::TrailingAfterQuote, 4, 31)));
    let corpora: [&[u8]; 7] = [
        &b"a,b\r\n\"c\"\"d\",e\r\n\r\nf\r"[..],
        b"\"q\r\nz\",y\r\np,q,r\r\n",
        b"x,l\"m,n\r\n\"a\"\"b\",end",
        b"a\rb\r\r\nc,\"d\"e\r\n",
        b"\"a\nb\",\"\",\"c\r\nd\"\r\n",
        b"ab\"defgh\r\n",
        b"abcd\"fgh\r\n",
    ];
    let cap_opts: [Options; 4] = [
        Options {
            max_field_bytes: 6,
            ..Options::RFC4180
        },
        Options {
            max_fields_per_row: 3,
            ..Options::RFC4180
        },
        Options {
            max_field_bytes: 5,
            max_fields_per_row: 2,
            ..Options::RFC4180
        },
        Options {
            strict_quotes: true,
            max_field_bytes: 4,
            ..Options::RFC4180
        },
    ];
    for o in cap_opts {
        for c in corpora {
            let bad = scan_all_error(c, o);
            if bad.is_none() {
                assert_all_stream_parity(c, o)?;
            } else {
                for sz in 1..c.len() {
                    assert_eq!(capture_pull_err(c, sz, o), bad);
                    assert_eq!(capture_push_err(c, sz, o), bad);
                }
            }
        }
    }
    let cdata: &[u8] = b"key,value\r\n1,\"first\r\nsecond\"\r2,\"x\"\"y\"\n\n3,tail,";
    for sz in 1..cdata.len() {
        let (n, ln) = stream_count_chunks(cdata, sz, STRICT)?;
        assert_eq!(n, 5);
        assert_eq!(ln, 6);
    }
    let mut rb = StreamReader::new(STRICT);
    assert_eq!(rb.feed_count(b"a,b\r\n\"one\r")?, 1);
    assert_eq!(
        capture_count_err(&mut rb, b"\ntwo\",b\nx\"y\n"),
        Some(fault(Problem::BareQuote, 4, 20))
    );
    // feed_carry clears probe_active before finish_cold_step error so next_row reports the same error.
    let mut rp = StreamReader::new(STRICT);
    let _ = rp.feed_sink(b"\"a", &mut noop)?;
    let e1 = capture_feed_err(&mut rp, b"\"x", &mut s);
    let e2: Option<Error> = rp.next_row(&mut spans).err();
    assert_eq!(e1, Some(fault(Problem::TrailingAfterQuote, 1, 4)));
    assert_eq!(e2, e1);
    Ok(())
}

#[test]
fn owned_pulls_preserve_earlier_records_across_needmore_real_compaction_and_finish() -> Result<()> {
    let mut r = StreamReader::new(SEMI_SQ);
    let mut rec = OwnedRecord::new();
    let mut out = Vec::<u8>::new();
    r.feed(b"'a,b';'x''y'\r\n'left");
    assert!(matches!(
        r.next_record(&mut rec)?,
        StreamStep::Row(Row { fields: 2, .. })
    ));
    assert_eq!(rec.field(1), b"x'y");
    write_record(&mut out, &rec, &Options::RFC4180);
    assert!(matches!(r.next_record(&mut rec)?, StreamStep::NeedMore));
    r.feed(b"\nright';'\t'\n\n''");
    assert_eq!(rec.field(0), b"a,b");
    r.finish();
    while matches!(r.next_record(&mut rec)?, StreamStep::Row(_)) {
        write_record(&mut out, &rec, &Options::RFC4180);
    }
    assert_eq!(&out, b"\"a,b\",x'y\n\"left\nright\",\t\n\n\"\"\n");
    assert!(matches!(r.next_record(&mut rec)?, StreamStep::Eof));
    // Trigger real amortized compaction (consumed >= 4096 B and >= half of buffer) while holding `rec`.
    let mut rc = StreamReader::new(SEMI_SQ);
    let mut big = Vec::<u8>::with_capacity(4300);
    big.extend_from_slice(b"'a,b';'");
    push_rep(&mut big, b'x', 4200);
    big.extend_from_slice(b"'\r\n'tail");
    rc.feed(&big);
    assert!(matches!(
        rc.next_record(&mut rec)?,
        StreamStep::Row(Row { fields: 2, .. })
    ));
    assert!(matches!(rc.next_record(&mut rec)?, StreamStep::NeedMore));
    let before_len = rc.buffer().len();
    assert!(before_len > 4096);
    assert!(rc.buffered_bytes() < before_len);
    rc.feed(b"';'done'\n");
    assert_eq!(rc.buffer().len(), rc.buffered_bytes());
    assert!(rc.buffer().len() < before_len);
    assert_eq!(rec.field(0), b"a,b");
    assert_eq!(rec.field(1).len(), 4200);
    assert_eq!(rec.field(1)[0], b'x');
    assert_eq!(rec.field(1)[4199], b'x');
    assert!(matches!(
        rc.next_record(&mut rec)?,
        StreamStep::Row(Row { fields: 2, .. })
    ));
    assert_eq!(rec.field(0), b"tail");
    assert_eq!(rec.field(1), b"done");
    rc.finish();
    assert!(matches!(rc.next_record(&mut rec)?, StreamStep::Eof));
    Ok(())
}

pub fn owned_pulls_round_trip_and_re_encode_across_dialects_on_seeded_streams_run(
    seed: u64,
) -> Result<()> {
    let mut rec = OwnedRecord::new();
    let mut t = Tape::new(seed);
    let dialects: [Options; 3] = [Options::RFC4180, Options::TSV, SEMI_SQ_STRICT];
    let alpha: [u8; 10] = [b',', b'\t', b';', b'"', b'\'', b'\r', b'\n', 0, 0xff, b'a'];
    for _ in 0..24 {
        let d1 = dialects[t.pick(dialects.len())];
        let d2 = dialects[t.pick(dialects.len())];
        let nrows = t.pick(8);
        let mut rows = Vec::with_capacity(nrows);
        for _ in 0..nrows {
            let ncols = t.pick(6);
            let mut row = Vec::with_capacity(ncols);
            for _ in 0..ncols {
                let mut f = Vec::with_capacity(12);
                for _ in 0..t.pick(12) {
                    f.push(alpha[t.pick(alpha.len())]);
                }
                row.push(f);
            }
            rows.push(row);
        }
        let enc = format_rows_bytes(&rows, d1);
        let ev = &enc;
        let mut sr = StreamReader::new(d1);
        let mut re = Vec::<u8>::new();
        let mut at = 0;
        while at < ev.len() {
            let step = (ev.len() - at).min(t.uint_span(1, 13));
            sr.feed(&ev[at..at + step]);
            at += step;
            while matches!(sr.next_record(&mut rec)?, StreamStep::Row(_)) {
                write_record(&mut re, &rec, &d2);
            }
        }
        sr.finish();
        while matches!(sr.next_record(&mut rec)?, StreamStep::Row(_)) {
            write_record(&mut re, &rec, &d2);
        }
        let (dec, _) = parse_all_fields(&re, d2)?;
        assert_eq!(dec, rows);
    }
    Ok(())
}

#[test]
fn owned_pulls_round_trip_and_re_encode_across_dialects_on_seeded_streams() -> Result<()> {
    for seed in 0..SEEDS {
        owned_pulls_round_trip_and_re_encode_across_dialects_on_seeded_streams_run(seed)?;
    }
    Ok(())
}

#[test]
fn skip_comments_discards_huge_fragments_splits_crlf_and_keeps_markers_inside_quotes() -> Result<()>
{
    let mut r = StreamReader::new(STRICT);
    r.feed(b"#\"");
    for _ in 0..128 {
        assert!(!r.skip_comments(b'#'));
        assert_eq!(r.buffered_bytes(), 0);
        r.feed(b"not csv \"ignored\"");
    }
    r.feed(b"\r");
    assert!(!r.skip_comments(b'#'));
    assert_eq!(r.buffered_bytes(), 1);
    r.feed(b"\n#second\r\"a\n#b\"\n#last");
    assert!(r.skip_comments(b'#'));
    assert_eq!(r.line(), 3);
    let mut rec = OwnedRecord::new();
    assert!(matches!(r.next_record(&mut rec)?, StreamStep::Row(_)));
    assert_eq!(rec.field(0), b"a\n#b");
    assert_eq!(r.line(), 5);
    assert!(!r.skip_comments(b'#'));
    r.finish();
    assert!(r.skip_comments(b'#'));
    assert!(matches!(r.next_record(&mut rec)?, StreamStep::Eof));
    let data: &[u8] = b"#'ignored\r\n'a\r\n#b';'c''d'\r#tail'\nlast;#value\n";
    let (_, reference) = oracle_scan(
        b"\r\n'a\r\n#b';'c''d'\r\n\nlast;#value\n",
        SEMI_SQ_STRICT,
        FieldDecode::Unescape,
    )?;
    for cut in 0..=data.len() {
        let mut rr = StreamReader::new(SEMI_SQ_STRICT);
        let mut s = rec_sink_new(true);
        rr.feed(&data[0..cut]);
        while rr.skip_comments(b'#') && matches!(rr.scan_row(&mut s)?, StreamStep::Row(_)) {}
        rr.feed(&data[cut..data.len()]);
        rr.finish();
        while rr.skip_comments(b'#') && matches!(rr.scan_row(&mut s)?, StreamStep::Row(_)) {}
        assert_eq!(rr.consumed_bytes(), data.len());
        assert_eq!(s.rows.len(), 2);
        assert_eq!(s.rows[0], reference.rows[1]);
        assert_eq!(s.rows[1], reference.rows[3]);
        assert_eq!(s.row_lines[0], reference.row_lines[1]);
        assert_eq!(s.row_lines[1], reference.row_lines[3]);
    }
    let com: &[u8] = b"#\"ignored comment\r\n#second\na,b\n";
    let mut rc = StreamReader::new(Options::RFC4180);
    let mut nc = 0;
    for i in 0..com.len() {
        rc.feed(&com[i..i + 1]);
        if rc.skip_comments(b'#') {
            nc += rc.feed_count(b"")?;
        }
    }
    rc.finish();
    let _ = rc.skip_comments(b'#');
    assert_eq!(nc + rc.finish_count()?, 1);
    assert_eq!(rc.line(), 4);
    assert_eq!(rc.consumed_bytes(), com.len());
    let mut rc2 = StreamReader::new(Options::RFC4180);
    rc2.feed(b"#first\r");
    assert!(!rc2.skip_comments(b'#'));
    rc2.feed(b"\n#second\na");
    assert!(rc2.skip_comments(b'#'));
    assert_eq!(rc2.feed_count(b",b")?, 0);
    assert_eq!(rc2.feed_count(b",c\n")?, 1);
    assert_eq!(rc2.finish_count()?, 0);
    assert_eq!(rc2.line(), 4);
    Ok(())
}

// Prefix/block counts, projection fast paths, track_lines, and budgets
#[test]
fn prefix_and_block_counts_enforce_tight_limits_caps_and_crlf_256_byte_seams() -> Result<()> {
    let opts = Options::RFC4180;
    let tight = Options {
        max_field_bytes: 3,
        max_fields_per_row: 2,
        ..Options::RFC4180
    };
    assert_eq!(
        count_rows_prefix(b"h\r\n1,2\n\"x", 0, 1, &tight, false)?,
        CountResult {
            consumed: 7,
            rows: 2,
            line: 3
        }
    );
    let s = count_rows_prefix(b"a\rb\r", 0, 1, &tight, false)?;
    assert_eq!(s.consumed, 2);
    assert_eq!(s.rows, 1);
    let mut buf = Vec::<u8>::new();
    for _ in 0..128 {
        buf.extend_from_slice(b"a,b\n");
    }
    buf.extend_from_slice(b"last");
    let mut r = StreamReader::new(STRICT);
    assert_eq!(r.feed_count(&buf)?, 128);
    assert_eq!(r.buffered_bytes(), 4);
    assert_eq!(
        capture_count_err(&mut r, b"a\nb\"c\n"),
        Some(fault(Problem::BareQuote, 130, 520))
    );
    let mut narrow = StreamReader::new(Options {
        max_fields_per_row: 128,
        ..Options::RFC4180
    });
    buf.clear();
    push_rep(&mut buf, b',', 128);
    buf.push(b'\n');
    assert_eq!(
        capture_count_err(&mut narrow, &buf),
        Some(fault(Problem::TooManyFields, 1, 129))
    );
    let mut base = Vec::<u8>::with_capacity(400);
    while base.len() < 340 {
        base.extend_from_slice(b"123,abc,99\r\n");
    }
    {
        assert_eq!(count_rows(&base, &opts)?, base.len() / 12);
    }
    base.extend_from_slice(b"x,y");
    assert_eq!(count_rows(&base, &opts)?, base.len() / 12 + 1);
    let mut b256 = Vec::<u8>::with_capacity(300);
    while b256.len() < 244 {
        b256.extend_from_slice(b"ab,cd,efgh\r\n");
    }
    while b256.len() < 255 {
        b256.push(b'x');
    }
    b256.extend_from_slice(b"\r\"q1\r\nq2\",z\r\n");
    let (c1, a1, o1) = plain_count_crlf_prefix(&b256, b'"');
    assert!(!o1);
    assert_eq!(c1, 252);
    assert_eq!(a1, 21);
    assert_eq!(count_rows(&b256, &opts)?, 23);
    let mut b257 = Vec::<u8>::with_capacity(360);
    while b257.len() < 240 {
        b257.extend_from_slice(b"ab,cd,efgh\r\n");
    }
    while b257.len() < 255 {
        b257.push(b'y');
    }
    b257.extend_from_slice(b"\r\n\"q\",w\r\n");
    {
        let (c2, a2, o2) = plain_count_crlf_prefix(&b257, b'"');
        assert!(!o2);
        assert_eq!(c2, 257);
        assert_eq!(a2, 21);
        assert_eq!(count_rows(&b257, &opts)?, 22);
    }
    let mut extra = 0;
    while b257.len() < 340 {
        b257.extend_from_slice(b"1,2,3\r\n");
        extra += 1;
    }
    let (c3, a3, o3) = plain_count_crlf_prefix(&b257, b'"');
    assert!(!o3);
    assert_eq!(c3, 240);
    assert_eq!(a3, 20);
    assert_eq!(count_rows(&b257, &opts)?, 22 + extra);
    Ok(())
}

#[test]
fn feed_projected_plain_path_matches_feed_sink_across_seams_column_picks_and_fallbacks()
-> Result<()> {
    let opts = Options::RFC4180;
    let mut b = Vec::<u8>::with_capacity(640);
    b.extend_from_slice(b"\nc0,c1,c2,c3,c4,c5,c6,c7\n\n,\n,,\ntrail0,trail1,\nonly\npre,");
    push_rep(&mut b, b'w', 72);
    b.extend_from_slice(b",mid,");
    push_rep(&mut b, b'm', 66);
    b.extend_from_slice(b",post,z\n");
    for c in 0..72 {
        if c > 0 {
            b.push(b',');
        }
        b.push(b'k');
        push_num(&mut b, c);
    }
    b.extend_from_slice(b"\n\nr0,r1,r2\ntail0,tail1,tail2,tail3");
    let data = &b;
    let sel_0: Vec<usize> = vec![0];
    let sel_1: Vec<usize> = vec![1];
    let sel_2: Vec<usize> = vec![2];
    let sel_70: Vec<usize> = vec![70];
    let sel_sp: Vec<usize> = vec![0, 3, 5];
    let sel_wd: Vec<usize> = vec![0, 1, 64, 70];
    let sel_jump: Vec<usize> = vec![0, 2, 5, 11];
    let sel_02: Vec<usize> = vec![0, 2];
    for sz in [
        1, 7, 16, 17, 31, 32, 63, 64, 65, 127, 128, 129, 191, 192, 193, 256, 1024,
    ] {
        let (pa, fa, ta) = check_plain_chunks(data, sz, opts, Cols::All, ProjRoute::Plain)?;
        let (pn, _, _) = check_plain_chunks(data, sz, opts, Cols::Pick(&[]), ProjRoute::Plain)?;
        let (p0, _, _) = check_plain_chunks(data, sz, opts, Cols::Pick(&sel_0), ProjRoute::Plain)?;
        let (p2, _, _) = check_plain_chunks(data, sz, opts, Cols::Pick(&sel_2), ProjRoute::Plain)?;
        let (p70, _, _) =
            check_plain_chunks(data, sz, opts, Cols::Pick(&sel_70), ProjRoute::Plain)?;
        let (psp, _, _) =
            check_plain_chunks(data, sz, opts, Cols::Pick(&sel_sp), ProjRoute::Plain)?;
        let (pwd, _, _) =
            check_plain_chunks(data, sz, opts, Cols::Pick(&sel_wd), ProjRoute::Plain)?;
        if sz >= 128 {
            assert!(pa > 0);
            assert!(pn > 0);
            assert!(p0 > 0);
            assert!(p2 > 0);
            assert!(p70 > 0);
            assert!(psp > 0);
            assert!(pwd > 0);
        }
        if sz == 1024 {
            assert_eq!(ta, 12);
            assert_eq!(pa, 11);
            assert_eq!(fa, 1);
        }
    }
    let mut term = Vec::<u8>::with_capacity(data.len() + 2);
    term.extend_from_slice(data);
    term.extend_from_slice(b"\n\n");
    assert_eq!(
        check_plain_chunks(&term, 1024, opts, Cols::Pick(&sel_sp), ProjRoute::Plain)?,
        (13, 0, 13)
    );
    assert_eq!(
        check_plain_chunks(data, 1024, LAZY, Cols::All, ProjRoute::Plain)?,
        (11, 1, 12)
    );
    let mut semi = Vec::<u8>::new();
    for i in 0..16 {
        semi.extend_from_slice(b"a;");
        push_num(&mut semi, i);
        semi.extend_from_slice(b";b;c;d\n");
    }
    semi.extend_from_slice(b"last;row");
    assert_eq!(
        check_plain_chunks(&semi, 512, SEMI_SQ, Cols::Pick(&sel_sp), ProjRoute::Plain)?,
        (16, 1, 17)
    );
    let mut tsv = Vec::<u8>::new();
    for i in 0..16 {
        tsv.extend_from_slice(b"x\t");
        push_num(&mut tsv, i);
        tsv.extend_from_slice(b"\ty\tz\n");
    }
    assert_eq!(
        check_plain_chunks(
            &tsv,
            512,
            Options::TSV,
            Cols::Pick(&sel_2),
            ProjRoute::Plain
        )?,
        (16, 0, 16)
    );
    for pad in 0..80 {
        let mut pb = Vec::<u8>::with_capacity(384);
        push_rep(&mut pb, b'p', pad);
        pb.extend_from_slice(b",c1,c2\n\n,a,,b,\nv0,v1,v2,v3,v4,v5,v6,v7,v8,v9,v10,v11\n");
        push_rep(&mut pb, b'q', 70);
        pb.extend_from_slice(b",after\n\nend0,end1,end2");
        assert_eq!(
            check_plain_chunks(&pb, 1024, opts, Cols::All, ProjRoute::Plain)?,
            (6, 1, 7)
        );
        assert_eq!(
            check_plain_chunks(&pb, 1024, opts, Cols::Pick(&[]), ProjRoute::Plain)?.0,
            6
        );
        assert_eq!(
            check_plain_chunks(&pb, 1024, opts, Cols::Pick(&sel_1), ProjRoute::Plain)?.0,
            6
        );
        assert_eq!(
            check_plain_chunks(&pb, 1024, opts, Cols::Pick(&sel_jump), ProjRoute::Plain)?.0,
            6
        );
    }
    let mut lane = Vec::<u8>::new();
    push_rep(&mut lane, b'a', 63);
    lane.extend_from_slice(b",\n");
    push_rep(&mut lane, b'b', 62);
    lane.extend_from_slice(b"\n\n");
    push_rep(&mut lane, b'c', 62);
    lane.extend_from_slice(b",x\n");
    assert_eq!(
        check_plain_chunks(&lane, 512, opts, Cols::All, ProjRoute::Plain)?,
        (4, 0, 4)
    );
    assert_eq!(
        check_plain_chunks(&lane, 512, opts, Cols::Pick(&sel_1), ProjRoute::Plain)?.0,
        4
    );
    let mut two = Vec::<u8>::new();
    for i in 0..24 {
        two.extend_from_slice(b"row");
        push_num(&mut two, i);
        two.extend_from_slice(b",alpha,beta,gamma\n");
    }
    two.extend_from_slice(b"final_a,final_b,final_c");
    let tv = &two;
    for cut in [
        63,
        64,
        65,
        128,
        129,
        134,
        140,
        192,
        tv.len() - 10,
        tv.len() - 3,
    ] {
        let mut rp = StreamReader::new(opts);
        let mut rf = StreamReader::new(opts);
        let mut sp = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_jump), FieldLog::Record);
        let mut sf = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_jump), FieldLog::Record);
        step_plain_parity(&mut rp, &mut sp, &mut rf, &mut sf, tv, 0, cut)?;
        step_plain_parity(&mut rp, &mut sp, &mut rf, &mut sf, tv, cut, tv.len() - cut)?;
        finish_plain_parity(&mut rp, &mut sp, &mut rf, &mut sf, tv.len())?;
        assert!(sp.plain_rows > 0);
    }
    let mut spfx = Vec::<u8>::new();
    spfx.extend_from_slice(b"a,b\n\nc,d,\n");
    push_rep(&mut spfx, b'x', 140);
    assert_eq!(spfx.len(), 150);
    spfx.extend_from_slice(b",done\n");
    for i in 0..12 {
        spfx.extend_from_slice(b"next");
        push_num(&mut spfx, i);
        spfx.extend_from_slice(b",1,2,3\n");
    }
    let mut rps = StreamReader::new(opts);
    let mut rfs = StreamReader::new(opts);
    let mut sps = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_1), FieldLog::Record);
    let mut sfs = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_1), FieldLog::Record);
    step_plain_parity(&mut rps, &mut sps, &mut rfs, &mut sfs, &spfx, 0, 150)?;
    assert_eq!(sps.plain_rows, 3);
    assert_eq!(rps.buffered_bytes(), 140);
    step_plain_parity(
        &mut rps,
        &mut sps,
        &mut rfs,
        &mut sfs,
        &spfx,
        150,
        spfx.len() - 150,
    )?;
    assert_eq!(sps.plain_rows, 15);
    assert_eq!(sps.fallback_rows, 1);
    finish_plain_parity(&mut rps, &mut sps, &mut rfs, &mut sfs, spfx.len())?;
    let mut plain = Vec::<u8>::new();
    for i in 0..20 {
        plain.push(b'k');
        push_num(&mut plain, i);
        plain.extend_from_slice(b",v,w\n");
    }
    let pv = &plain;
    assert_eq!(
        check_plain_chunks(pv, 512, opts, Cols::Pick(&sel_02), ProjRoute::Fallback)?,
        (0, 20, 20)
    );
    let mut rt1 = StreamReader::new(opts);
    let mut rt2 = StreamReader::new(opts);
    let mut st1 = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_02), FieldLog::Record);
    let mut st2 = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_02), FieldLog::Record);
    for (route, wp, wf) in [
        (ProjRoute::Plain, 20, 0),
        (ProjRoute::Fallback, 20, 20),
        (ProjRoute::Plain, 40, 20),
    ] {
        st1.route = route;
        assert_eq!(
            rt1.feed_projected(pv, &mut st1)?,
            rt2.feed_sink(pv, &mut st2)?
        );
        assert_eq!(st1.plain_rows, wp);
        assert_eq!(st1.fallback_rows, wf);
    }
    finish_plain_parity(&mut rt1, &mut st1, &mut rt2, &mut st2, pv.len() * 3)?;
    let mut q_pfx = Vec::<u8>::new();
    q_pfx.extend_from_slice(&pv[0..128]);
    q_pfx.extend_from_slice(b"bad\"quote,x\nok,y\n");
    let mut q_tail = Vec::<u8>::new();
    q_tail.extend_from_slice(pv);
    q_tail.extend_from_slice(b"pending\"tail");
    let mut cr_b = Vec::<u8>::new();
    cr_b.extend_from_slice(pv);
    cr_b.extend_from_slice(b"crlf,row\r\nbare\rtail");
    let mut cr_t = Vec::<u8>::new();
    cr_t.extend_from_slice(pv);
    cr_t.extend_from_slice(b"pending\rtail");
    let mut no_lf = Vec::<u8>::new();
    push_rep(&mut no_lf, b'n', 140);
    assert_eq!(
        check_plain_chunks(&q_pfx, 512, opts, Cols::All, ProjRoute::Plain)?.0,
        0
    );
    assert_eq!(
        check_plain_chunks(&q_tail, 512, opts, Cols::All, ProjRoute::Plain)?.0,
        0
    );
    assert_eq!(
        check_plain_chunks(&cr_b, 512, opts, Cols::All, ProjRoute::Plain)?.0,
        0
    );
    assert_eq!(
        check_plain_chunks(&cr_t, 512, opts, Cols::All, ProjRoute::Plain)?.0,
        0
    );
    assert_eq!(
        check_plain_chunks(&no_lf, 256, opts, Cols::All, ProjRoute::Plain)?,
        (0, 1, 1)
    );
    let (ep1, ef1) = capture_plain_and_sink_err(&q_pfx, STRICT);
    assert!(matches!(
        ep1,
        Some(Error {
            problem: Problem::BareQuote,
            ..
        })
    ));
    assert_eq!(ep1, ef1);
    let mut rsp = StreamReader::new(STRICT);
    let mut rsf = StreamReader::new(STRICT);
    let mut ssp = proj_sink(ProjRoute::Plain, Cols::All, FieldLog::Record);
    let mut ssf = proj_sink(ProjRoute::Plain, Cols::All, FieldLog::Record);
    let ip: Option<Error> = rsp.feed_projected(&q_tail, &mut ssp).err();
    let ife: Option<Error> = rsf.feed_sink(&q_tail, &mut ssf).err();
    assert!(matches!(
        ip,
        Some(Error {
            problem: Problem::BareQuote,
            ..
        })
    ));
    assert_eq!(ip, ife);
    let cap128 = Options {
        max_field_bytes: 128,
        max_fields_per_row: 128,
        ..Options::RFC4180
    };
    assert_eq!(
        check_plain_chunks(pv, 512, cap128, Cols::Pick(&sel_02), ProjRoute::Plain)?,
        (20, 0, 20)
    );
    assert_eq!(
        check_plain_chunks(
            pv,
            512,
            Options {
                max_field_bytes: 64,
                ..Options::RFC4180
            },
            Cols::All,
            ProjRoute::Plain
        )?,
        (0, 20, 20)
    );
    let mut ofb = Vec::<u8>::new();
    push_rep(&mut ofb, b'a', 129);
    ofb.push(b'\n');
    let mut ocb = Vec::<u8>::new();
    push_rep(&mut ocb, b',', 128);
    ocb.push(b'\n');
    let (ofp, off) = capture_plain_and_sink_err(&ofb, cap128);
    assert!(matches!(
        ofp,
        Some(Error {
            problem: Problem::FieldTooLarge,
            ..
        })
    ));
    assert_eq!(ofp, off);
    let (ocp, ocf) = capture_plain_and_sink_err(&ocb, cap128);
    assert!(matches!(
        ocp,
        Some(Error {
            problem: Problem::TooManyFields,
            ..
        })
    ));
    assert_eq!(ocp, ocf);
    let mut mb = Vec::<u8>::with_capacity(256);
    for _ in 0..16 {
        mb.extend_from_slice(b"alpha,beta,12\n");
    }
    let routes: [(ProjRoute, usize, usize, usize); 3] = [
        (ProjRoute::Fallback, 0, 0, 16),
        (ProjRoute::Plain, 16, 0, 0),
        (ProjRoute::Quoted, 0, 13, 3),
    ];
    for (route, wp, wq, wf) in routes {
        let mut rm = StreamReader::new(opts);
        let mut sm = proj_sink(route, Cols::Pick(&[]), FieldLog::Discard);
        assert_eq!(rm.feed_projected(&mb, &mut sm)?.rows, 16);
        assert_eq!(sm.plain_rows, wp);
        assert_eq!(sm.quoted_rows, wq);
        assert_eq!(sm.fallback_rows, wf);
    }
    Ok(())
}

#[test]
fn feed_projected_quoted_path_matches_scan_all_and_reports_exact_has_quote_flags() -> Result<()> {
    let opts = Options::RFC4180;
    let sel_1: Vec<usize> = vec![1];
    for pad in 0..80 {
        let mut b = Vec::<u8>::with_capacity(360);
        push_rep(&mut b, b'p', pad);
        b.extend_from_slice(b",\"");
        push_rep(&mut b, b'x', 60);
        b.extend_from_slice(b"\"\"escaped\"\"yyy\",");
        push_rep(&mut b, b'z', 70);
        b.extend_from_slice(b",\"back\"\"quote\"\nnext,row\npartial,");
        push_rep(&mut b, b'q', 90);
        b.push(b'\n');
        let (want, reference) = oracle_scan(&b, opts, FieldDecode::Raw)?;
        let mut r = StreamReader::new(opts);
        let mut probe = rec_sink_new(false);
        let st = r.feed_projected(&b, &mut probe)?;
        let tail = r.finish_sink(&mut probe)?;
        assert_eq!(st.rows + tail.rows, 3);
        assert_eq!(st.fields + tail.fields, want.fields);
        assert!(probe.quoted_rows > 0);
        assert!(probe.rollbacks >= 1);
        assert!(rec_eq(&probe, &reference));
    }
    let want_flags: [bool; 10] = [
        false, true, false, true, false, true, false, true, false, false,
    ];
    for pad in 0..80 {
        for cols in [Cols::Pick(&[]), Cols::Pick(&sel_1)] {
            let mut b = Vec::<u8>::with_capacity(512);
            push_rep(&mut b, b'p', pad);
            b.extend_from_slice(
                b",a\n\"q1\",b\nplain,c\n\"q2\",\"q3\"\n\n\"m1\nm2\",d\ne,f\n\"lead\",",
            );
            push_rep(&mut b, b't', 90);
            b.extend_from_slice(b"\nclean1,x\nclean2,");
            push_rep(&mut b, b'u', 70);
            b.extend_from_slice(b"\ntail,\"end\"\n");
            push_rep(&mut b, b'z', 70);
            b.push(b'\n');
            let mut r = StreamReader::new(opts);
            let mut s = proj_sink(ProjRoute::Quoted, cols, FieldLog::Discard);
            let _ = r.feed_projected(&b, &mut s)?;
            let _ = r.finish_sink(&mut s)?;
            assert!(!s.quote_flag_mismatch);
            assert_eq!(s.rows.len(), 12);
            assert!(s.quoted_rows >= want_flags.len());
            for i in 0..want_flags.len() {
                assert_eq!(s.quote_flags[i], want_flags[i]);
            }
        }
    }
    let mut l63 = Vec::<u8>::with_capacity(192);
    l63.push(b'"');
    push_rep(&mut l63, b'a', 62);
    l63.extend_from_slice(b"\"\nplain,row\n");
    push_rep(&mut l63, b'z', 70);
    l63.push(b'\n');
    let mut rl = StreamReader::new(opts);
    let mut sl = proj_sink(ProjRoute::Quoted, Cols::Pick(&[]), FieldLog::Discard);
    let _ = rl.feed_projected(&l63, &mut sl)?;
    let _ = rl.finish_sink(&mut sl)?;
    assert!(!sl.quote_flag_mismatch);
    assert!(sl.quoted_rows >= 2);
    assert!(sl.quote_flags[0]);
    assert!(!sl.quote_flags[1]);
    Ok(())
}

#[test]
fn feed_carry_feed_direct_and_scan_row_agree_on_mixed_fast_paths_and_64_byte_boundaries()
-> Result<()> {
    let opts = Options::RFC4180;
    let bnd = build_boundary_stream();
    assert_stream_parity_sizes(&bnd, opts, &[1, 3, 7, 16, 31, 64, 65, 127, 128, 1024])?;
    let mut corpus = Vec::<u8>::with_capacity(1400);
    for i in 0..18 {
        corpus.extend_from_slice(b"r,alpha,beta,123456\n");
        if (i % 5) == 2 {
            corpus.extend_from_slice(b"c1,c2,c3\r\nd1,d2\re1,e2\r\n");
        }
        if (i % 7) == 3 {
            corpus.extend_from_slice(b"\"q\"\"a\",\"m\nn\",plain\n");
        }
    }
    push_rep(&mut corpus, b'p', 140);
    corpus.extend_from_slice(b",end\n");
    let cv = &corpus;
    let (rst, _) = oracle_scan(cv, STRICT, FieldDecode::Unescape)?;
    assert_eq!(rst.rows, count_rows(cv, &STRICT)?);
    let csizes: [usize; 14] = [1, 2, 3, 7, 63, 64, 65, 128, 255, 256, 257, 511, 512, 513];
    assert_stream_parity_sizes(cv, STRICT, &csizes)?;
    for csz in csizes {
        let (cnt, _) = stream_count_chunks(cv, csz, STRICT)?;
        assert_eq!(cnt, rst.rows);
    }
    let mut bad = Vec::<u8>::with_capacity(600);
    while bad.len() < 520 {
        bad.extend_from_slice(b"a,b,c,d\n");
    }
    bad.extend_from_slice(b"x,bad\"q,z");
    let mut rb = StreamReader::new(STRICT);
    let mut sb = rec_sink_new(true);
    assert!(matches!(
        capture_feed_err(&mut rb, &bad, &mut sb),
        Some(Error {
            problem: Problem::BareQuote,
            ..
        })
    ));
    Ok(())
}

#[test]
fn fieldsink_receives_caller_options_track_lines_with_exact_stream_lines() -> Result<()> {
    let mut big = Vec::<u8>::with_capacity(512);
    for _ in 0..20 {
        big.extend_from_slice(b"row,alpha,beta,123456\n");
    }
    let bv = &big;
    let mut sb = Vec::<u8>::with_capacity(512);
    sb.extend_from_slice(b"p1,p2,p3\n");
    push_rep(&mut sb, b'x', 140);
    sb.extend_from_slice(b",tail\n\"q1\nq2\",after\nmid1,mid2,mid3,mid4,mid5,mid6,mid7,mid8,mid9,mid10,mid11,mid12,mid13\nok,\"q\"bad\n");
    let mut bs = Vec::<u8>::with_capacity(512);
    bs.extend_from_slice(bv);
    bs.extend_from_slice(b"bad,\"unclosed");
    let want_sr = scan_all_error(&sb, STRICT);
    let want_u = scan_all_error(&bs, STRICT);
    let want_b = scan_all_error(b"a,b\nok,x\"y\n", STRICT);
    assert!(matches!(
        want_sr,
        Some(Error {
            problem: Problem::TrailingAfterQuote,
            ..
        })
    ));
    assert!(matches!(
        want_u,
        Some(Error {
            problem: Problem::UnclosedQuote,
            ..
        })
    ));
    assert!(matches!(
        want_b,
        Some(Error {
            problem: Problem::BareQuote,
            ..
        })
    ));
    for mode in [LineTrack::Off, LineTrack::On] {
        let track = matches!(mode, LineTrack::On);
        let opts = Options {
            strict_quotes: true,
            track_lines: track,
            ..Options::RFC4180
        };
        let mut r1 = StreamReader::new(opts);
        let mut s1 = obs_sink(opts);
        assert_eq!(
            r1.feed_sink(b"a,b\n", &mut s1)?,
            ScanStats {
                rows: 1,
                fields: 2,
                line: 2
            }
        );
        assert_eq!(r1.line(), 2);
        assert_eq!(s1.row_lines[0], 2);
        assert_obs_track(&s1, mode, 2, 1);
        let mut r2 = StreamReader::new(opts);
        let mut s2 = obs_sink(opts);
        assert_eq!(
            r2.feed_sink(b"a,b", &mut s2)?,
            ScanStats {
                rows: 0,
                fields: 0,
                line: 1
            }
        );
        assert_eq!(
            r2.feed_sink(b",c\n", &mut s2)?,
            ScanStats {
                rows: 1,
                fields: 3,
                line: 2
            }
        );
        assert_eq!(s2.row_lines[0], 2);
        assert_obs_track(&s2, mode, 3, 1);
        let mut r2e = StreamReader::new(opts);
        let mut s2e = obs_sink(opts);
        let _ = r2e.feed_sink(b"a,b\n", &mut s2e)?;
        assert_eq!(capture_feed_err(&mut r2e, b"ok,x\"y\n", &mut s2e), want_b);
        assert_obs_track(&s2e, mode, 2, 1);
        let mut r3 = StreamReader::new(opts);
        let mut s3 = obs_sink(opts);
        r3.feed(&sb);
        r3.finish();
        for (wf, wl) in [(3, 2), (2, 3), (2, 5), (13, 6)] {
            let StreamStep::Row(rw) = r3.scan_row(&mut s3)? else {
                panic!("not reached");
            };
            assert_eq!(rw.fields, wf);
            assert_eq!(rw.line, wl);
        }
        assert_eq!(r3.line(), 6);
        assert_eq!(capture_scan_err(&mut r3, &mut s3), want_sr);
        assert_obs_track(&s3, mode, 20, 4);
        let mut r4 = StreamReader::new(opts);
        let mut s4 = obs_sink(opts);
        assert_eq!(
            r4.feed_sink(bv, &mut s4)?,
            ScanStats {
                rows: 20,
                fields: 80,
                line: 21
            }
        );
        assert_eq!(r4.line(), 21);
        for i in 0..20 {
            assert_eq!(s4.row_lines[i], i + 2);
        }
        let _ = r4.feed_sink(b"bad,\"unclosed", &mut s4)?;
        assert_obs_track(&s4, mode, 80, 20);
        // On EOF, the direct cold step emits the preceding field "bad" before raising UnclosedQuote.
        assert_eq!(capture_finish_err(&mut r4, &mut s4), want_u);
        assert_obs_track(&s4, mode, 81, 20);
        let mut s5 = obs_sink(opts);
        assert_eq!(
            scan_all(bv, &opts, &mut s5)?,
            ScanStats {
                rows: 20,
                fields: 80,
                line: if track { 21 } else { 0 }
            }
        );
        assert_eq!(s5.row_lines[0], (if track { 2 } else { 0 }));
        assert_obs_track(&s5, mode, 80, 20);
        let mut cur = Cursor::new(0, 1);
        let mut s6 = obs_sink(opts);
        let Some(r6) = cur.scan_row(bv, &opts, &mut s6)? else {
            panic!("not reached");
        };
        assert_eq!(r6.fields, 4);
        assert_eq!(r6.line, (if track { 2 } else { 0 }));
        assert_obs_track(&s6, mode, 4, 1);
    }
    Ok(())
}

#[test]
fn streamstate_spill_and_clear_behave_identically_at_compile_time_and_run_time() -> Result<()> {
    assert!(crate::mode::tests::stream_state_spill_ok());
    Ok(())
}

#[test]
fn streaming_stays_linear_on_1_byte_chunks_steady_carry_and_amortized_compaction() -> Result<()> {
    let opts = Options::RFC4180;
    let mut lr = Vec::<u8>::with_capacity(9000);
    lr.push(b'"');
    for i in 0..4096 {
        lr.push(if (i % 97) == 0 { b'\n' } else { b'a' });
    }
    lr.extend_from_slice(b"\"\n");
    push_rep(&mut lr, b'b', 4096);
    lr.push(b'\n');
    let (want_l, rec_l) = oracle_scan(&lr, opts, FieldDecode::Unescape)?;
    let (sp, rp, sf, rf) = stream_1byte_budget(&lr, opts)?;
    assert_eq!(sp, want_l);
    assert!(rec_eq(&rp, &rec_l));
    assert_eq!(sf, want_l);
    assert!(rec_eq(&rf, &rec_l));
    let bnd = build_boundary_stream();
    let want_rows = count_rows(&bnd, &opts)?;
    let mut rs = StreamReader::with_capacity(opts, 4096);
    let mut ns = NoopSink {};
    let warm = rs.feed_sink(&bnd, &mut ns)?.rows;
    assert_eq!(rs.buffered_bytes(), 0);
    let (steady, max_carry) = feed_sink_steady_budget(&mut rs, &bnd, 63)?;
    assert_eq!(
        warm + steady + rs.finish_sink(&mut ns)?.rows,
        want_rows * 64
    );
    assert_eq!(max_carry, 0);
    let mut lp = Vec::<u8>::with_capacity(131_080);
    push_rep(&mut lp, b'a', 131_072);
    lp.extend_from_slice(b"\ntail");
    let mut rw = StreamReader::new(Options {
        max_field_bytes: 512_000,
        max_fields_per_row: 512_000,
        ..Options::RFC4180
    });
    assert_eq!(feed_count_1byte_budget(&mut rw, &lp)?, 1);
    assert_eq!(rw.finish_count()?, 1);
    assert_eq!(rw.line(), 2);
    assert_eq!(rw.consumed_bytes(), lp.len());
    let mut dp = Vec::<u8>::with_capacity(70_010);
    push_rep(&mut dp, b'b', 70_000);
    dp.push(b'\n');
    let mut rd = StreamReader::new(opts);
    assert_eq!(feed_count_1byte_budget(&mut rd, &dp)?, 1);
    assert_eq!(rd.finish_count()?, 0);
    assert_eq!(rd.line(), 2);
    assert_eq!(rd.consumed_bytes(), dp.len());
    let mut qb = Vec::<u8>::new();
    push_rep(&mut qb, b'c', 2048);
    qb.extend_from_slice(b"\"\n");
    let mut rl = StreamReader::new(opts);
    assert_eq!(feed_count_1byte_budget(&mut rl, &qb)?, 1);
    assert_eq!(rl.finish_count()?, 0);
    let mut rsq = StreamReader::new(STRICT);
    for i in 0..2048 {
        assert_eq!(rsq.feed_count(&qb[i..i + 1])?, 0);
    }
    assert_eq!(
        capture_count_err(&mut rsq, &qb[2048..2049]),
        Some(fault(Problem::BareQuote, 1, 2049))
    );
    let mut crb = Vec::<u8>::new();
    push_rep(&mut crb, b'd', 2048);
    crb.extend_from_slice(b"\r\n");
    let mut rcr = StreamReader::new(opts);
    assert_eq!(feed_count_1byte_budget(&mut rcr, &crb)?, 1);
    assert_eq!(rcr.finish_count()?, 0);
    assert_eq!(rcr.line(), 2);
    let mut bcr = Vec::<u8>::new();
    push_rep(&mut bcr, b'e', 2048);
    bcr.extend_from_slice(b"\rx\n");
    let mut rbcr = StreamReader::new(opts);
    assert_eq!(feed_count_1byte_budget(&mut rbcr, &bcr)?, 2);
    assert_eq!(rbcr.finish_count()?, 0);
    assert_eq!(rbcr.line(), 3);
    let mut rt = StreamReader::new(Options {
        max_field_bytes: 5,
        max_fields_per_row: 4,
        ..Options::RFC4180
    });
    assert_eq!(feed_count_1byte_budget(&mut rt, b"aa,bb,cc,dd\n")?, 1);
    assert_eq!(rt.finish_count()?, 0);
    let mut rm = StreamReader::new(opts);
    rm.feed(b"a,b\nc,");
    assert_eq!(rm.feed_count(b"d\n")?, 2);
    assert_eq!(rm.finish_count()?, 0);
    let mut alt = Vec::<u8>::new();
    push_rep(&mut alt, b'f', 4096);
    alt.push(b'\n');
    let mut ra = StreamReader::new(opts);
    let mut na = 0;
    for i in 0..alt.len() {
        na += if (i & 1) == 0 {
            ra.feed_sink(&alt[i..i + 1], &mut ns)?.rows
        } else {
            ra.feed_count(&alt[i..i + 1])?
        };
    }
    assert_eq!(na, 1);
    assert_eq!(ra.finish_count()?, 0);
    let mut all = Vec::<u8>::with_capacity(65536);
    let mut row_ends: Vec<usize> = vec![];
    for i in 0..1600 {
        push_num(&mut all, i);
        all.extend_from_slice(if (i & 1) == 0 {
            &b",\"v\"\","[..]
        } else {
            &b",\"val,"[..]
        });
        push_num(&mut all, i % 17);
        all.extend_from_slice(if (i & 1) == 0 {
            &b"\",ok\r\n"[..]
        } else {
            &b"\",ok\n"[..]
        });
        row_ends.push(all.len());
    }
    let (saw_def, saw_ne, seen) = feed_amortized_budget(&all, &row_ends, opts)?;
    assert!(saw_def);
    assert!(saw_ne);
    assert_eq!(seen, 1600);
    let mut r2 = StreamReader::new(opts);
    let mut sp: Vec<FieldSpan> = vec![];
    r2.feed(&all[0..8192]);
    assert!(matches!(r2.next_row(&mut sp)?, StreamStep::Row(_)));
    r2.feed(&all[8192..8200]);
    assert!(r2.buffer().len() > r2.buffered_bytes());
    r2.feed(&all[8200..all.len()]);
    let mut sk = rec_sink_new(false);
    let dr = r2.drain_sink(&mut sk)?.rows;
    let fr = r2.finish_sink(&mut sk)?.rows;
    assert_eq!(1 + dr + fr, 1600);
    assert_eq!(r2.consumed_bytes(), all.len());
    Ok(())
}
