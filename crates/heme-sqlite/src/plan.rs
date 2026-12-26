//! `--plan`: names the access path of a query in Blood's vocabulary.
//!
//! Blood reports what its own executor did. SQLite plans independently, so this is derived from the
//! shape of the statement and `EXPLAIN QUERY PLAN`, and can differ where the two optimizers do.
use crate::lex::{Token, lex};
use rusqlite::Connection;

pub const CONSTANT: &str = "constant row (no FROM)";
const TABLE_SCAN: &str = "full table scan";
const DERIVED: &str = "derived table scan";

struct Query<'a> {
    sql: &'a str,
    /// Tokens outside any parentheses, plus every opening parenthesis.
    top: Vec<Token>,
}

impl Query<'_> {
    fn new(sql: &str) -> Query<'_> {
        let mut depth = 0;
        let mut top = vec![];
        for t in lex(sql) {
            if t.is(sql, ")") {
                depth -= 1;
            } else if depth == 0 {
                top.push(t);
            }
            depth += i32::from(t.is(sql, "("));
        }
        Query { sql, top }
    }
    fn is(&self, i: usize, words: &[&str]) -> bool {
        self.top
            .get(i)
            .is_some_and(|t| words.iter().any(|w| t.is(self.sql, w)))
    }
    fn find(&self, from: usize, words: &[&str]) -> Option<usize> {
        (from..self.top.len()).find(|i| self.is(*i, words))
    }
    /// Source text from token `i` up to token `j`.
    fn text(&self, i: usize, j: usize) -> &str {
        let end = self.top.get(j).map_or(self.sql.len(), |t| t.at);
        self.sql[self.top[i].at..end].trim()
    }

    /// Whether the outermost LIMIT is the constant zero.
    fn limit_zero(&self, db: &Connection) -> bool {
        let Some(l) = (0..self.top.len()).rfind(|i| self.is(*i, &["LIMIT"])) else {
            return false;
        };
        let (mut from, mut to) = (l + 1, self.top.len());
        if let Some(c) = self.find(from, &[","]) {
            from = c + 1; // LIMIT offset, count
        } else if let Some(o) = self.find(from, &["OFFSET"]) {
            to = o;
        }
        if from >= to {
            return false;
        }
        let expr = self.text(from, to);
        let constant = !expr.bytes().any(|b| b.is_ascii_alphabetic());
        constant
            && db
                .query_row(&format!("SELECT ({expr}) = 0"), [], |r| r.get::<_, bool>(0))
                .unwrap_or(false)
    }
}

/// `(is a view or virtual table, is WITHOUT ROWID)`; `None` when no such object exists.
fn object(db: &Connection, name: &str) -> Option<(bool, bool)> {
    let sql = "SELECT type <> 'table', wr FROM pragma_table_list WHERE schema='main' AND name=? COLLATE NOCASE";
    db.query_row(sql, [name], |r| Ok((r.get(0)?, r.get(1)?)))
        .ok()
}

fn single_table(
    q: &Query,
    db: &Connection,
    select: usize,
    from: usize,
    end: usize,
) -> &'static str {
    let name = q.top[from + 1].unquoted(q.sql);
    let with = q.is(0, &["WITH"]);
    let cte = with
        && q.top[..select]
            .iter()
            .any(|t| t.is_name() && t.unquoted(q.sql).eq_ignore_ascii_case(&name));
    let without_rowid = match object(db, &name) {
        _ if cte || q.is(from + 1, &["("]) || q.is(from + 2, &["("]) => return DERIVED,
        Some((true, _)) => return DERIVED,
        Some((_, w)) => w,
        None => false,
    };
    let projection: String = q
        .text(select + 1, from)
        .split_whitespace()
        .collect::<String>()
        .to_ascii_lowercase();
    if projection.starts_with("count(*)") && !projection.contains(',') && end == q.top.len() {
        return "count(*) by counting b-tree cells";
    }
    let steps: Vec<String> = db
        .prepare(&format!("EXPLAIN QUERY PLAN {}", q.sql))
        .and_then(|mut s| s.query_map([], |r| r.get(3))?.collect())
        .unwrap_or_default();
    let step = steps
        .iter()
        .find(|s| s.starts_with("SCAN") || s.starts_with("SEARCH"))
        .map_or("", String::as_str);
    let scan = if without_rowid {
        "primary index scan (WITHOUT ROWID)"
    } else {
        TABLE_SCAN
    };
    // Blood probes neither IN lists nor OR branches.
    let filter_end = q
        .find(end, &["GROUP", "ORDER", "LIMIT"])
        .unwrap_or(q.top.len());
    let several = (end..filter_end).any(|i| q.is(i, &["IN", "OR"]));
    let equality = step.contains("=?");
    match () {
        // A search without a condition is SQLite's min/max shortcut.
        () if step.starts_with("SEARCH") && !step.contains('(') => scan,
        () if several => scan,
        () if step.contains("(rowid=?)") => "rowid seek in the table b-tree",
        () if step.contains("(rowid") => "rowid range in the table b-tree",
        () if step.starts_with("SEARCH") && equality => "secondary index equality probe",
        () if step.starts_with("SEARCH") => "secondary index range",
        () if step.contains("INDEX") && q.find(end, &["ORDER"]).is_some() => {
            "full secondary index scan"
        }
        () => scan,
    }
}

/// Describes the path of a `SELECT`, `WITH` or `VALUES` statement.
pub fn describe(db: &Connection, sql: &str) -> &'static str {
    let q = Query::new(sql);
    if q.limit_zero(db) {
        return "no rows (LIMIT 0)";
    }
    if q.find(0, &["UNION", "INTERSECT", "EXCEPT"]).is_some() {
        return "compound select";
    }
    let Some(select) = q.find(0, &["SELECT"]) else {
        return CONSTANT;
    };
    // `IS DISTINCT FROM` is an operator, not a clause.
    let from = (select..q.top.len())
        .find(|i| q.is(*i, &["FROM"]) && !(q.is(i - 1, &["DISTINCT"]) && *i > select + 2));
    let Some(from) = from.filter(|f| f + 1 < q.top.len()) else {
        return CONSTANT;
    };
    let clauses = ["WHERE", "GROUP", "HAVING", "WINDOW", "ORDER", "LIMIT"];
    let end = q.find(from, &clauses).unwrap_or(q.top.len());
    if !(from..end).any(|i| q.is(i, &[",", "JOIN"])) {
        return single_table(&q, db, select, from, end);
    }
    let rowid = (from..q.top.len()).any(|i| q.is(i, &["rowid", "oid", "_rowid_"]));
    let equality = (from..q.top.len()).any(|i| q.is(i, &["=", "==", "USING"]));
    if equality && !rowid {
        "hash join"
    } else {
        "nested-loop join"
    }
}
