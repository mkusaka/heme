use super::*;

pub fn match_empty_rows(db: &mut Database, query: &str) -> Result<Vec<i64>, Error> {
    fts_t_ids(
        db,
        "SELECT rowid FROM docs WHERE docs MATCH ?1 ORDER BY rowid",
        &[OwnedVal::text(query)],
    )
}

#[test]
fn fts5_empty_token_phrases_drop_inside_implicit_and_groups_around_and() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts-match-empty.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE VIRTUAL TABLE docs USING fts5(a)")?;
        fts_t_exec(
            db,
            "INSERT INTO docs VALUES('foo bar'), ('foo'), ('bar'), ('_')",
        )?;
        // Multi-term mixed groups (quoted and bare zero-token `_`) match only row 1.
        let both_hits: [Str; 7] = [
            Str::lit("\"bar\" AND \"-\" \"foo\""),
            Str::lit("\"foo\" \"-\" AND \"bar\""),
            Str::lit("\"-\" \"foo\" AND \"-\" \"bar\" \"-\""),
            Str::lit("\"foo\" \"\" AND \"bar\""),
            Str::lit("\"foo\" AND \"\" \"bar\""),
            Str::lit("foo _ AND bar"),
            Str::lit("foo AND _ bar"),
        ];
        for query in both_hits.iter() {
            let rows = match_empty_rows(db, query)?;
            assert!(fts_t_rows_eq(&rows, &[1]));
        }
        // Single-term groups with empty phrases keep the remaining term and match rows 1 and 2.
        let foo_hits: [Str; 4] = [
            Str::lit("\"foo\" \"-\""),
            Str::lit("\"-\" \"foo\""),
            Str::lit("\"-\" \"foo\" \"-\""),
            Str::lit("foo _"),
        ];
        for query in foo_hits.iter() {
            let rows = match_empty_rows(db, query)?;
            assert!(fts_t_rows_eq(&rows, &[1, 2]));
        }
        // An entire implicit-AND group with zero tokens still yields no matches.
        let misses: [Str; 11] = [
            Str::lit("\"foo\" AND \"-\""),
            Str::lit("\"-\" \"-\" AND \"bar\""),
            Str::lit("\"foo\" AND \"-\" AND \"bar\""),
            Str::lit("\"foo\" AND \"-\" \"bar\" \"-\" AND \"-\""),
            Str::lit("\"-\" AND \"foo\" \"bar\""),
            Str::lit("\"foo\" \"bar\" AND \"-\""),
            Str::lit("\"-\""),
            Str::lit("\"-\" \"-\""),
            Str::lit("foo AND _"),
            Str::lit("_ AND bar"),
            Str::lit("_"),
        ];
        for query in misses.iter() {
            let rows = match_empty_rows(db, query)?;
            assert_eq!(rows.len() as u64, 0);
        }
        // Malformed empty/dangling AND forms still fail with Sql.
        let tokenizer = FtsTokenizer {
            porter: false,
            remove_diacritics: 1,
        };
        for &bad in [
            "",
            "   ",
            "AND",
            "foo AND",
            "foo AND AND bar",
            "\"foo\" AND* \"bar\"",
        ]
        .iter()
        {
            let mut retained: u64 = 0;
            assert!(matches!(
                fts_parse_match(tokenizer, bad.as_bytes(), &mut retained),
                Err(Error::Sql(_))
            ));
        }
        Ok(())
    }
}
