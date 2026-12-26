//! Refuses SQL that SQLite would run but Blood's engine does not support.
use crate::error::Error;
use crate::lex::{Kind, Token, lex};

const MAX_BYTES: usize = 1 << 20;
const MAX_TOKENS: usize = 1 << 15;

/// Scalar, aggregate and window functions of the Blood engine, plus the names SQLite gives the
/// operators it implements as functions.
const FUNCTIONS: &[&str] = &[
    "abs",
    "acos",
    "acosh",
    "asin",
    "asinh",
    "atan",
    "atan2",
    "atanh",
    "avg",
    "ceil",
    "ceiling",
    "changes",
    "char",
    "coalesce",
    "concat",
    "concat_ws",
    "cos",
    "cosh",
    "count",
    "cume_dist",
    "current_date",
    "current_time",
    "current_timestamp",
    "date",
    "datetime",
    "degrees",
    "dense_rank",
    "exp",
    "first_value",
    "floor",
    "format",
    "glob",
    "group_concat",
    "hex",
    "if",
    "ifnull",
    "iif",
    "instr",
    "json",
    "json_array",
    "json_array_length",
    "json_error_position",
    "json_extract",
    "json_insert",
    "json_object",
    "json_patch",
    "json_quote",
    "json_remove",
    "json_replace",
    "json_set",
    "json_type",
    "json_valid",
    "julianday",
    "lag",
    "last_insert_rowid",
    "last_value",
    "lead",
    "length",
    "like",
    "likelihood",
    "likely",
    "ln",
    "log",
    "log10",
    "log2",
    "lower",
    "ltrim",
    "match",
    "max",
    "min",
    "mod",
    "nth_value",
    "ntile",
    "nullif",
    "octet_length",
    "percent_rank",
    "pi",
    "pow",
    "power",
    "printf",
    "quote",
    "radians",
    "random",
    "randomblob",
    "rank",
    "replace",
    "round",
    "row_number",
    "rtrim",
    "sign",
    "sin",
    "sinh",
    "soundex",
    "sqlite_version",
    "sqrt",
    "strftime",
    "string_agg",
    "substr",
    "substring",
    "sum",
    "tan",
    "tanh",
    "time",
    "timediff",
    "total",
    "total_changes",
    "trim",
    "trunc",
    "typeof",
    "unhex",
    "unicode",
    "unixepoch",
    "unlikely",
    "upper",
    "zeroblob",
    "->",
    "->>",
];

pub fn supports_function(name: &str) -> bool {
    // `sqlite_rename_*` and friends are how SQLite itself carries out ALTER TABLE.
    FUNCTIONS.iter().any(|f| f.eq_ignore_ascii_case(name))
        || ["sqlite_rename", "sqlite_drop", "sqlite_fail"]
            .iter()
            .any(|p| name.starts_with(p))
}

struct Words<'a> {
    sql: &'a str,
    toks: Vec<Token>,
}

impl Words<'_> {
    fn is(&self, i: usize, words: &[&str]) -> bool {
        self.toks
            .get(i)
            .is_some_and(|t| words.iter().any(|w| t.is(self.sql, w)))
    }
    fn at(&self, i: usize) -> usize {
        self.toks.get(i).map_or(self.sql.len(), |t| t.at)
    }
    /// Index just after the parenthesis that closes the one at `open`.
    fn skip_parens(&self, open: usize) -> usize {
        let mut depth = 0;
        for i in open..self.toks.len() {
            depth += i32::from(self.is(i, &["("]));
            depth -= i32::from(self.is(i, &[")"]));
            if depth == 0 {
                return i + 1;
            }
        }
        self.toks.len()
    }
}

/// `CREATE ...` forms: no temporary objects, `CREATE TABLE AS`, expression indexes, or virtual
/// tables other than FTS5.
fn create(w: &Words) -> Result<(), Error> {
    if w.is(1, &["TEMP", "TEMPORARY"]) {
        return Err(Error::Unsupported);
    }
    if w.is(1, &["VIRTUAL"]) {
        let using = (0..w.toks.len()).find(|i| w.is(*i, &["USING"]));
        let Some(using) = using else { return Ok(()) };
        // Column names are never followed by `=`; options are, and only these exist in Blood.
        let known = [
            "content",
            "content_rowid",
            "contentless_delete",
            "tokenize",
            "columnsize",
            "detail",
        ];
        let option = |i: usize| w.is(i + 1, &["="]) && !w.is(i, &known);
        let refused = !w.is(using + 1, &["fts5"]) || (using..w.toks.len()).any(option);
        return if refused {
            Err(Error::Unsupported)
        } else {
            Ok(())
        };
    }
    let index = w.is(1, &["INDEX"]) || (w.is(1, &["UNIQUE"]) && w.is(2, &["INDEX"]));
    // The name may be preceded by IF NOT EXISTS and a schema.
    let body = (2..w.toks.len()).find(|i| w.is(*i, &["("]) || (!index && w.is(*i, &["AS"])));
    let Some(body) = body else { return Ok(()) };
    if w.is(1, &["TABLE"]) && w.is(body, &["AS"]) {
        return Err(Error::Unsupported);
    }
    if index {
        let end = w.skip_parens(body) - 1;
        let mut i = body + 1;
        while i < end {
            if !w.toks[i].is_name() {
                return Err(Error::Unsupported);
            }
            i += 1;
            if w.is(i, &["COLLATE"]) {
                i += 2;
            }
            if w.is(i, &["ASC", "DESC"]) {
                i += 1;
            }
            if i < end && !w.is(i, &[","]) {
                return Err(Error::Unsupported);
            }
            i += 1;
        }
    }
    Ok(())
}

/// Whether the token before `i` ends an operand, so a word at `i` is a binary operator.
fn follows_operand(w: &Words, i: usize) -> bool {
    let Some(t) = i.checked_sub(1).map(|p| w.toks[p]) else {
        return false;
    };
    match t.kind {
        Kind::Punct => t.is(w.sql, ")"),
        Kind::Word => ![
            "SELECT", "WHERE", "AND", "OR", "ON", "AS", "BY", "THEN", "WHEN",
        ]
        .iter()
        .any(|k| t.is(w.sql, k)),
        _ => true,
    }
}

/// Clauses that are refused wherever they appear.
fn clauses(w: &Words) -> Result<(), Error> {
    // For each open parenthesis: is it the argument list of a call?
    let mut calls = vec![];
    for i in 0..w.toks.len() {
        let next = |words: &[&str]| w.is(i + 1, words);
        let unsupported = match () {
            () if w.is(i, &["("]) => {
                let name = i.checked_sub(1).map(|p| w.toks[p]);
                let keyword = [
                    "IN", "OVER", "AS", "VALUES", "FROM", "JOIN", "FILTER", "EXISTS",
                ];
                let call = name
                    .is_some_and(|t| t.is_name() && !keyword.iter().any(|k| t.is(w.sql, k)))
                    && !next(&["SELECT", "WITH", "VALUES"]);
                calls.push(call);
                false
            }
            () if w.is(i, &[")"]) => {
                calls.pop();
                false
            }
            () if w.is(i, &["WITH"]) => next(&["RECURSIVE"]),
            () if w.is(i, &["NATURAL"]) => {
                next(&["JOIN", "LEFT", "INNER", "CROSS", "RIGHT", "FULL"])
            }
            () if w.is(i, &["RIGHT", "FULL"]) => next(&["JOIN", "OUTER"]),
            () if w.is(i, &["REGEXP"]) => follows_operand(w, i) && !next(&["("]),
            () if w.is(i, &["NOT"]) => next(&["MATCH", "REGEXP"]),
            // An aggregate's own ORDER BY.
            () if w.is(i, &["ORDER"]) => next(&["BY"]) && calls.last() == Some(&true),
            () => false,
        };
        if unsupported {
            return Err(Error::Unsupported);
        }
        // `name(` in a FROM clause is a table-valued function; only two exist in Blood.
        if w.is(i, &["FROM", "JOIN"]) && w.is(i + 2, &["("]) && w.toks[i + 1].is_name() {
            let f = w.toks[i + 1].unquoted(w.sql).to_ascii_lowercase();
            if f != "json_each" && f != "json_tree" {
                return Err(Error::Unsupported);
            }
        }
        if w.is(i, &["FROM", "JOIN"])
            && next(&["dbstat", "sqlite_temp_schema", "sqlite_temp_master"])
        {
            return Err(Error::NotFound);
        }
        if w.is(i, &["temp"]) && next(&["."]) {
            return Err(Error::Unsupported);
        }
        if w.is(i, &["COLLATE"])
            && let Some(name) = w.toks.get(i + 1)
            && !["binary", "nocase", "rtrim"]
                .contains(&name.unquoted(w.sql).to_ascii_lowercase().as_str())
        {
            return Err(Error::Unsupported);
        }
        if w.is(i, &["AS"]) && next(&[")"]) {
            return Err(Error::Sql(w.at(i + 1)));
        }
    }
    Ok(())
}

/// Checks one statement (without its `;`).
pub fn check(sql: &str) -> Result<(), Error> {
    let w = Words {
        sql,
        toks: lex(sql),
    };
    let insert = w.is(0, &["INSERT", "REPLACE"]);
    // A long VALUES list is streamed and has no such limit.
    if !insert && (sql.len() > MAX_BYTES || w.toks.len() > MAX_TOKENS) {
        return Err(Error::Unsupported);
    }
    if w.is(0, &["EXPLAIN", "ATTACH", "DETACH", "ANALYZE"]) {
        return Err(Error::Unsupported);
    }
    if w.is(0, &["VACUUM"]) {
        let i = 1 + usize::from(w.is(1, &["main"]));
        return match w.toks.get(i) {
            None => Ok(()),
            Some(t) if i == 1 && t.is_name() || w.is(i, &["INTO"]) => Err(Error::Unsupported),
            Some(t) => Err(Error::Sql(t.at)),
        };
    }
    if w.is(0, &["UPDATE"]) {
        update(&w)?;
    }
    if insert {
        repeated_column(&w)?;
    }
    if w.is(0, &["WITH"]) {
        let change = |i: &usize| w.is(*i, &["INSERT", "UPDATE", "DELETE"]);
        if let Some(i) = (1..w.toks.len()).find(change) {
            return Err(Error::Sql(w.at(i)));
        }
    }
    if w.is(0, &["CREATE"]) {
        create(&w)?;
    }
    clauses(&w)
}

/// `UPDATE ... FROM` and row-value assignments, which SQLite would accept.
fn update(w: &Words) -> Result<(), Error> {
    let mut i = 1;
    while i < w.toks.len() {
        if w.is(i, &["("]) {
            if w.is(i - 1, &["SET"]) {
                return Err(Error::Sql(w.at(i)));
            }
            i = w.skip_parens(i);
            continue;
        }
        if w.is(i, &["FROM"]) && !w.is(i - 1, &["DISTINCT"]) {
            return Err(Error::Sql(w.at(i)));
        }
        i += 1;
    }
    Ok(())
}

/// `INSERT INTO t(a, a)`: SQLite keeps one of the values.
fn repeated_column(w: &Words) -> Result<(), Error> {
    let stop = ["(", "VALUES", "SELECT", "WITH", "DEFAULT"];
    let Some(open) = (1..w.toks.len()).find(|i| w.is(*i, &stop)) else {
        return Ok(());
    };
    if !w.is(open, &["("]) {
        return Ok(());
    }
    let mut seen: Vec<String> = vec![];
    for t in &w.toks[open..w.skip_parens(open)] {
        if t.is_name() {
            let name = t.unquoted(w.sql).to_ascii_lowercase();
            if seen.contains(&name) {
                return Err(Error::Unsupported);
            }
            seen.push(name);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_statements_are_refused() {
        for s in [
            "EXPLAIN SELECT 1",
            "ATTACH 'x' AS y",
            "VACUUM INTO 'x'",
            "VACUUM other",
            "CREATE TEMP TABLE t(x)",
            "CREATE TABLE t AS SELECT 1",
            "CREATE VIRTUAL TABLE t USING rtree(a)",
            "CREATE INDEX i ON t(a+1)",
            "CREATE INDEX i ON t(lower(a))",
            "WITH RECURSIVE a AS (SELECT 1) SELECT 1",
            "SELECT * FROM a NATURAL JOIN b",
            "SELECT * FROM a FULL OUTER JOIN b ON 1",
            "SELECT a REGEXP 'x'",
            "SELECT group_concat(a ORDER BY a) FROM t",
            "SELECT * FROM pragma_table_info('t')",
            "SELECT * FROM temp.t",
            "SELECT 1 COLLATE other",
            "INSERT INTO t(a, b, A) VALUES(1,2,3)",
            "CREATE VIRTUAL TABLE t USING fts5(a, prefix='2')",
        ] {
            assert_eq!(check(s), Err(Error::Unsupported), "{s}");
        }
        assert_eq!(check("UPDATE t SET a=1 FROM u"), Err(Error::Sql(17)));
        assert_eq!(check("UPDATE t SET (a)=(1)"), Err(Error::Sql(13)));
        assert_eq!(
            check("WITH a AS (SELECT 1) DELETE FROM t"),
            Err(Error::Sql(21))
        );
        assert_eq!(check("SELECT cast(1 AS)"), Err(Error::Sql(16)));
    }

    #[test]
    fn similar_supported_statements_pass() {
        for s in [
            "VACUUM",
            "VACUUM main",
            "CREATE INDEX i ON t(a COLLATE NOCASE DESC, \"b\") WHERE a > (1)",
            "CREATE VIRTUAL TABLE t USING fts5(a)",
            "CREATE VIEW v AS SELECT 1",
            "SELECT \"natural\", 'WITH RECURSIVE' FROM t",
            "SELECT row_number() OVER (ORDER BY a) FROM t",
            "SELECT count((SELECT a FROM t ORDER BY a))",
            "SELECT * FROM json_each('[]')",
            "UPDATE t SET a=(SELECT 1 FROM u) WHERE a IS DISTINCT FROM 1",
            "SELECT right FROM t",
        ] {
            assert_eq!(check(s), Ok(()), "{s}");
        }
    }

    #[test]
    fn functions_are_case_insensitive() {
        assert!(supports_function("ABS") && supports_function("->>"));
        assert!(!supports_function("json_pretty") && !supports_function("load_extension"));
    }
}
