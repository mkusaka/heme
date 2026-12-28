use super::*;

pub fn lex_spelling_inline_zero_alloc(
    q_plain: &[u8],
    t_plain: Token,
    n_plain: &[u8],
    tn_plain: Token,
) -> (Str, Str) {
    let _budget = AllocBudget::new(0);
    let r1 = span_text(q_plain, t_plain);
    let r2 = numeric_spelling(n_plain, tn_plain);
    (r1, r2)
}

// ---- one statement scan, slot numbering and prepared column names ----
pub fn lx_slots_match(a: &SlotPlan, b: &SlotPlan) -> bool {
    if a.count != b.count || a.uses.len() != b.uses.len() {
        return false;
    }
    for i in 0..a.uses.len() as u64 {
        if a.uses[i as usize].at != b.uses[i as usize].at {
            return false;
        }
        if a.uses[i as usize].end != b.uses[i as usize].end {
            return false;
        }
        if a.uses[i as usize].slot != b.uses[i as usize].slot {
            return false;
        }
    }
    true
}

pub fn lx_sink(src: &str) -> Result<TokenSink, Error> {
    let b = src.as_bytes();
    let mut out = TokenSink::new(b, true);
    let _ = scan_extent(b, lex_at(b, 0), &mut out)?;
    Ok(out)
}

pub fn lx_scan_err(src: &str) -> Option<Error> {
    match lx_sink(src) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

pub fn lx_slots_err(text: &str) -> Option<Error> {
    match number_slots(text.as_bytes()) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

pub fn lx_tok_slots_err(text: &str) -> Option<Error> {
    let toks = match tokenize(text.as_bytes()) {
        Ok(t) => t,
        Err(e) => return Some(e),
    };
    match slots_from_tokens(text.as_bytes(), &toks) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

/// Collecting tokens leaves the extent unchanged and yields exactly what
/// tokenize and number_slots see in the statement.
pub fn lx_check_scan(src: &str) -> Result<(), Error> {
    let b = src.as_bytes();
    let mut out = TokenSink::new(b, true);
    let got = scan_extent(b, lex_at(b, 0), &mut out)?;
    let want = sql_extent(b, 0)?;
    assert!(got.end == want.end && got.returning == want.returning);
    assert!(got.conflict == want.conflict && got.main_verb == want.main_verb);
    let slice = &src[..got.end as usize];
    let toks = tokenize(slice.as_bytes())?;
    assert!(out.keep && out.toks.len() == toks.len());
    for i in 0..toks.len() as u64 {
        assert!(out.toks[i as usize] == toks[i as usize]);
    }
    assert!(lx_slots_match(
        &slots_from_tokens(slice.as_bytes(), &out.toks)?,
        &number_slots(slice.as_bytes())?
    ));
    Ok(())
}

#[test]
fn statement_scan_tokens_match_tokenize_and_number_slots_across_sql_forms() -> TestResult {
    let nul = bytes_to_str(b"SELECT 1\0 + ?").unwrap_or_default();
    let nul_after = bytes_to_str(b"SELECT ?\0").unwrap_or_default();
    let cases: Vec<Str> = vec![
        Str::new(),
        Str::lit("   \t\r\n"),
        Str::lit("-- comment only"),
        Str::lit("/* block comment */"),
        Str::lit(";"),
        Str::lit("  ; SELECT 1"),
        Str::lit("CREATE"),
        Str::lit("CREATE;"),
        Str::lit("SELECT 1"),
        Str::lit("SELECT ?1, ?2, ?, ?32766 FROM t WHERE a=?1 AND b=?2 -- ?9"),
        Str::lit(
            "SELECT '?' || '''', '', \"a\"\"?\", [a?b], `x``??`, x'3f', X'3f3f' /* ? */ FROM t",
        ),
        Str::lit("SELECT 1;"),
        Str::lit("SELECT 1; -- trailing comment\n"),
        Str::lit("SELECT 1; /* block */"),
        Str::lit("SELECT a FROM t WHERE a=?; SELECT 2"),
        Str::lit("WITH c AS (SELECT ?) SELECT * FROM c"),
        Str::lit("INSERT INTO t VALUES(?) ON CONFLICT(a) DO UPDATE SET b=? RETURNING a;"),
        Str::lit("INSERT INTO t VALUES(?) ON CONFLICT DO NOTHING"),
        Str::lit("INSERT INTO t VALUES(?) ON CONFLICT (a, b) DO NOTHING RETURNING *"),
        Str::lit("SELECT * FROM a JOIN b ON a.id = b.id"),
        Str::lit("SELECT 1 ON ON CONFLICT DO UPDATE"),
        Str::lit("SELECT 1 ON CONFLICT ON CONFLICT DO NOTHING"),
        Str::lit("SELECT 1 ON CONFLICT RETURNING 2"),
        Str::lit("SELECT 1 ON CONFLICT;"),
        Str::lit("SELECT (ON CONFLICT DO NOTHING)"),
        Str::lit("SELECT \"ON\" CONFLICT DO NOTHING"),
        Str::lit("SELECT 1 ON CONFLICT (a) RETURNING b ON CONFLICT DO NOTHING"),
        Str::lit("SELECT ?1?2?"),
        Str::lit("SELECT ? 1, ?0007"),
        nul,
        nul_after,
        Str::lit(
            "CREATE TRIGGER tr AFTER INSERT ON t BEGIN UPDATE t SET a=1; UPDATE t SET b='; END'; END;",
        ),
        Str::lit("CREATE TRIGGER tr AFTER INSERT ON t BEGIN UPDATE t SET a=1; SELECT ?; END;"),
        Str::lit(
            "CREATE TRIGGER tr AFTER INSERT ON t WHEN NEW.a>0 BEGIN\nINSERT INTO log VALUES('A;' || CASE WHEN NEW.a>0 THEN NEW.a ELSE 0 END); END;",
        ),
        Str::lit(
            "create trigger tr after insert on t begin select 'x; END'; -- ; END\nselect 2; end",
        ),
        Str::lit("CREATE TRIGGER tr AFTER INSERT ON t BEGIN SELECT 1; END; SELECT 2"),
    ];
    for src in cases.iter() {
        lx_check_scan(src)?;
    }
    Ok(())
}

#[test]
fn statement_scan_finds_returning_on_conflict_and_trigger_ends() -> TestResult {
    let ins = b"INSERT INTO t VALUES(?) ON CONFLICT(a) DO UPDATE SET b=? RETURNING a; SELECT 9";
    let e = sql_extent(ins, 0)?;
    assert!(e.end == 68 && e.returning == Some(57) && e.conflict == Some(24));
    let trigger = b"CREATE TRIGGER tr AFTER INSERT ON t BEGIN UPDATE t SET a=1; SELECT 'x; END'; END; SELECT 2";
    assert_eq!(sql_extent(trigger, 0)?.end, 80);
    Ok(())
}

#[test]
fn statement_scan_reports_lexical_errors_and_slot_errors_stay_with_numbering() -> TestResult {
    assert!(lx_scan_err("SELECT 1 /* x") == Some(Error::Sql(9)));
    assert!(lx_scan_err("SELECT 'x") == Some(Error::Sql(7)));
    assert!(lx_scan_err("SELECT ?1abc") == Some(Error::Sql(8)));
    assert!(lx_scan_err("CREATE TRIGGER tr BEGIN 'unterminated") == Some(Error::Sql(24)));
    assert!(lx_slots_err("SELECT ?1abc") == Some(Error::Usage));
    let bad_slots: Vec<Str> = vec![
        Str::lit("SELECT ?0"),
        Str::lit("SELECT ?32767"),
        Str::lit("SELECT ?32766, ?"),
        Str::lit("SELECT ?1.5"),
        Str::lit("SELECT ?1_2"),
        Str::lit("SELECT ?1e2"),
        Str::lit("SELECT ?1$"),
        Str::lit("SELECT ?a"),
    ];
    for src in bad_slots.iter() {
        assert!(lx_slots_err(src) == Some(Error::Usage));
        assert!(lx_tok_slots_err(src) == Some(Error::Usage));
    }
    Ok(())
}

#[test]
fn statement_scan_drops_tokens_past_tokenize_s_caps_but_still_finds_the_extent() -> TestResult {
    let mut exact = Bytes::with_capacity(65_540);
    for _ in 0u64..32_768 {
        exact.extend_from_slice(b"1 ");
    }
    let kept = lx_sink(&bytes_to_str(&exact).unwrap_or_default())?;
    assert!(kept.keep && kept.toks.len() == 32_768);
    exact.extend_from_slice(b"1");
    let over_toks = bytes_to_str(&exact).unwrap_or_default();
    let dropped = lx_sink(&over_toks)?;
    assert!(!dropped.keep && dropped.toks.is_empty());
    assert!(matches!(
        tokenize(over_toks.as_bytes()),
        Err(Error::Unsupported)
    ));
    let mut over_bytes = Bytes::with_capacity(1_048_577);
    let chunk: &[u8] = b"                                                                ";
    for _ in 0u64..16_384 {
        over_bytes.extend_from_slice(chunk);
    }
    assert!(TokenSink::new(&over_bytes, true).keep);
    over_bytes.push(b' ');
    assert!(!TokenSink::new(&over_bytes, true).keep);
    Ok(())
}

#[test]
fn a_100_kib_comment_before_select_1_reserves_few_tokens() -> TestResult {
    let mut sparse = Bytes::with_capacity(102_420);
    sparse.extend_from_slice(b"/*");
    let chunk: &[u8] = b"                                                                ";
    for _ in 0u64..1_600 {
        sparse.extend_from_slice(chunk);
    }
    sparse.extend_from_slice(b"*/ SELECT 1");
    let src = bytes_to_str(&sparse).unwrap_or_default();
    // Both tokenize and the statement scan reserve token_reserve(len) slots.
    assert!(token_reserve(src.len() as u64) <= 256);
    assert!(tokenize(src.as_bytes())?.len() <= 8);
    assert!(lx_sink(&src)?.toks.len() <= 8);
    Ok(())
}

#[test]
fn legacy_parse_bound_reads_numbered_parameters() -> TestResult {
    let q = parse_bound("SELECT ?1 + ?2", &[OwnedVal::Int(20), OwnedVal::Int(22)])?;
    assert_eq!(q.cols.len() as u64, 1);
    let bad = parse_select("SELECT ?1");
    assert!(matches!(bad, Err(Error::Usage)));
    Ok(())
}

#[test]
fn prepared_column_names_keep_star_collate_nocase_case_and_rowid_alias_semantics() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE u(id INTEGER PRIMARY KEY, val TEXT); CREATE TABLE v(a INT, b TEXT); INSERT INTO u VALUES(1,'Hi'); INSERT INTO v VALUES(2,'ok')",
        )?;
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let star = db.prepare("SELECT * FROM u")?;
        let r1 = 'try_1: {
            assert_eq!(star.column_count(), 2);
            assert!(
                match star.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                } == b"id"
            );
            assert!(
                match star.column_name(1) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                } == b"val"
            );
            Ok(())
        };
        checked_finish(star, db)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        let proj = db.prepare("SELECT id, val, VAL, val COLLATE NOCASE, rowid FROM u")?;
        let r2 = 'try_2: {
            assert_eq!(proj.column_count(), 5);
            assert!(
                match proj.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                } == b"id"
            );
            assert!(
                match proj.column_name(1) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                } == b"val"
            );
            assert!(
                match proj.column_name(2) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                } == b"val"
            );
            assert!(
                match proj.column_name(3) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                } == b"val COLLATE NOCASE"
            );
            assert!(
                match proj.column_name(4) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                } == b"id"
            );
            Ok(())
        };
        checked_finish(proj, db)?;
        if let Err(e) = r2 {
            return Err(e.into());
        }
        let bare = db.prepare("SELECT rowid, oid FROM v")?;
        let r3 = 'try_3: {
            assert_eq!(bare.column_count(), 2);
            assert!(
                match bare.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                } == b"rowid"
            );
            assert!(
                match bare.column_name(1) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                } == b"rowid"
            );
            Ok(())
        };
        checked_finish(bare, db)?;
        if let Err(e) = r3 {
            return Err(e.into());
        }
        let mut single = db.prepare("SELECT val FROM u WHERE id=?1")?;
        let r4 = 'try_4: {
            assert!(single.column_count() == 1 && single.parameter_count() == 1);
            assert!(
                match single.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                } == b"val"
            );
            match single.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match single.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
            );
            assert!(text_is(
                match single.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                },
                b"Hi"
            ));
            assert!(
                (match single.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(single, db)?;
        if let Err(e) = r4 {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn prepare_sql_preserves_trailing_comments_past_1_mib_and_rejects_32_768_token_select() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut padded = Bytes::with_capacity(1_048_600);
        padded.extend_from_slice(b"SELECT 1; -- ");
        let chunk: &[u8] = b"                                                                ";
        for _ in 0u64..16_384 {
            padded.extend_from_slice(chunk);
        }
        let mut st = db.prepare(&bytes_to_str(&padded).unwrap_or_default())?;
        let r = 'try_5: {
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match test_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                1
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = r {
            return Err(e.into());
        }
        let mut wide = Bytes::with_capacity(66_000);
        wide.extend_from_slice(b"SELECT 1");
        for _ in 0u64..16_384 {
            wide.extend_from_slice(b"+1");
        }
        assert!(
            prepare_error(db, &bytes_to_str(&wide).unwrap_or_default()) == Some(Error::Unsupported)
        );
        Ok(())
    }
}

#[test]
fn span_text_and_numeric_spelling_fast_path_covers_unescaped_doubled_quotes_underscores_and_zero_alloc_sso()
-> TestResult {
    let q_plain = b"'hello_world'";
    let q_esc = b"'it''s ''ok'''";
    let q_lead = b"'''start'";
    let q_lone = b"'ab''"; // interior body is "ab'" (lone trailing quote -> stop + 1 == end)
    let q_empty = b"''";
    let q_id = b"\"my\"\"col\"";
    let q_br = b"[my col]";
    let t_plain = Token {
        kind: TK_STR,
        off: 0,
        len: q_plain.len() as u64,
    };
    let t_esc = Token {
        kind: TK_STR,
        off: 0,
        len: q_esc.len() as u64,
    };
    let t_lead = Token {
        kind: TK_STR,
        off: 0,
        len: q_lead.len() as u64,
    };
    let t_lone = Token {
        kind: TK_STR,
        off: 0,
        len: q_lone.len() as u64,
    };
    let t_empty = Token {
        kind: TK_STR,
        off: 0,
        len: q_empty.len() as u64,
    };
    let t_id = Token {
        kind: TK_QUOTED,
        off: 0,
        len: q_id.len() as u64,
    };
    let t_br = Token {
        kind: TK_QUOTED,
        off: 0,
        len: q_br.len() as u64,
    };
    assert_eq!(&*span_text(q_plain, t_plain), "hello_world");
    assert_eq!(&*span_text(q_esc, t_esc), "it's 'ok'");
    assert_eq!(&*span_text(q_lead, t_lead), "'start");
    assert_eq!(&*span_text(q_lone, t_lone), "ab'");
    assert_eq!(&*span_text(q_empty, t_empty), "");
    assert_eq!(&*span_text(q_id, t_id), "my\"col");
    assert_eq!(&*span_text(q_br, t_br), "my col");
    let n_plain = b"1234567890";
    let n_us = b"1_000_000";
    let n_edge = b"_1__0_";
    let tn_plain = Token {
        kind: TK_NUM,
        off: 0,
        len: n_plain.len() as u64,
    };
    assert_eq!(&*numeric_spelling(n_plain, tn_plain), "1234567890");
    assert_eq!(
        &*numeric_spelling(
            n_us,
            Token {
                kind: TK_NUM,
                off: 0,
                len: n_us.len() as u64
            }
        ),
        "1000000"
    );
    assert_eq!(
        &*numeric_spelling(
            n_edge,
            Token {
                kind: TK_NUM,
                off: 0,
                len: n_edge.len() as u64
            }
        ),
        "10"
    );
    let (r1, r2) = lex_spelling_inline_zero_alloc(q_plain, t_plain, n_plain, tn_plain);
    let _clobber = span_text(
        b"'012345678901234567890123456789''x'",
        Token {
            kind: TK_STR,
            off: 0,
            len: 35,
        },
    );
    assert!(r1 == "hello_world" && r2 == "1234567890");
    Ok(())
}

#[test]
fn blob_literals_stop_at_the_first_closing_quote_without_doubling_escapes() -> TestResult {
    let sql = "x'AB''CD'";
    let b = sql.as_bytes();
    let t1 = lex_at(b, 0);
    assert_eq!(t1.kind, TK_BLOB);
    assert_eq!(&*span_text(b, t1), "AB");
    let t2 = lex_at(b, tok_after(t1));
    assert_eq!(t2.kind, TK_STR);
    assert_eq!(&*span_text(b, t2), "CD");
    let empty = "X'' 'next'";
    let eb = empty.as_bytes();
    let e1 = lex_at(eb, 0);
    assert!(e1.kind == TK_BLOB && span_text(eb, e1) == "");
    let e2 = lex_at(eb, tok_after(e1));
    assert!(e2.kind == TK_STR && span_text(eb, e2) == "next");
    Ok(())
}
