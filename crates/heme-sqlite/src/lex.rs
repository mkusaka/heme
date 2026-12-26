//! SQL tokens and statement boundaries, following Blood's lexer. SQLite parses the statements;
//! this only splits scripts, positions errors and recognizes what Blood does not support.
use crate::error::Error;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Word,
    Number,
    String,
    Blob,
    Punct,
    /// `"x"`, `` `x` `` or `[x]`.
    Quoted,
    /// Unterminated or malformed.
    Bad,
}

#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub kind: Kind,
    pub at: usize,
    pub len: usize,
}

impl Token {
    pub fn end(&self) -> usize {
        self.at + self.len
    }
    pub fn text<'a>(&self, sql: &'a str) -> &'a str {
        &sql[self.at..self.end()]
    }
    /// Whether this is the keyword or punctuation `s`. Quoted names are never keywords.
    pub fn is(&self, sql: &str, s: &str) -> bool {
        matches!(self.kind, Kind::Word | Kind::Punct) && self.text(sql).eq_ignore_ascii_case(s)
    }
    /// The name or literal without its quotes.
    pub fn unquoted(&self, sql: &str) -> String {
        let t = self.text(sql);
        match self.kind {
            Kind::Quoted | Kind::String => {
                let (q, inner) = (&t[..1], &t[1..t.len() - 1]);
                if q == "[" {
                    inner.into()
                } else {
                    inner.replace(&q.repeat(2), q)
                }
            }
            _ => t.into(),
        }
    }
    pub fn is_name(&self) -> bool {
        matches!(self.kind, Kind::Word | Kind::Quoted)
    }
}

fn word_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c > 127
}
fn word_byte(c: u8) -> bool {
    word_start(c) || c.is_ascii_digit() || c == b'$'
}

/// End of a run of digits, where single underscores may separate them.
fn digits(b: &[u8], mut i: usize, ok: fn(&u8) -> bool) -> usize {
    while b.get(i).is_some_and(ok) {
        i += 1;
        if b.get(i) == Some(&b'_') && b.get(i + 1).is_some_and(ok) {
            i += 1;
        }
    }
    i
}

fn number(b: &[u8], at: usize) -> Token {
    let dec: fn(&u8) -> bool = u8::is_ascii_digit;
    let hex = b[at] == b'0' && matches!(b.get(at + 1), Some(b'x' | b'X'));
    let mut end;
    if hex {
        end = digits(b, at + 2, u8::is_ascii_hexdigit);
    } else {
        end = digits(b, at, dec);
        if b.get(end) == Some(&b'.') {
            end = digits(b, end + 1, dec);
        }
        if matches!(b.get(end), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(b.get(end + 1), Some(b'+' | b'-')));
            if b.get(end + 1 + sign).is_some_and(dec) {
                end = digits(b, end + 1 + sign, dec);
            }
        }
    }
    let bad = (hex && end == at + 2) || b.get(end).is_some_and(|c| word_start(*c) || *c == b'.');
    Token {
        kind: if bad { Kind::Bad } else { Kind::Number },
        at,
        len: end - at,
    }
}

/// The token at or after `at`; `None` at the end of the text.
pub fn next(sql: &str, mut at: usize) -> Option<Token> {
    let b = sql.as_bytes();
    let rest = |i: usize| b.get(i).copied().unwrap_or(0);
    loop {
        match (*b.get(at)?, rest(at + 1)) {
            (b' ' | b'\t' | b'\n' | b'\r' | 12, _) => at += 1,
            (b'-', b'-') => at += b[at..].iter().position(|c| *c == b'\n')?,
            (b'/', b'*') => match sql[at + 2..].find("*/") {
                Some(n) => at += n + 4,
                None => {
                    return Some(Token {
                        kind: Kind::Bad,
                        at,
                        len: b.len() - at,
                    });
                }
            },
            _ => break,
        }
    }
    let (c, n) = (b[at], rest(at + 1));
    let quoted = |kind: Kind, open: usize| {
        let q = b[open];
        let close = if q == b'[' { b']' } else { q };
        let mut i = open + 1;
        while let Some(p) = b[i..].iter().position(|x| *x == close) {
            i += p + 1;
            // A doubled quote stands for itself.
            if q != b'[' && kind != Kind::Blob && b.get(i) == Some(&q) {
                i += 1;
                continue;
            }
            return Token {
                kind,
                at,
                len: i - at,
            };
        }
        Token {
            kind: Kind::Bad,
            at,
            len: b.len() - at,
        }
    };
    Some(match c {
        b'\'' => quoted(Kind::String, at),
        b'"' | b'`' | b'[' => quoted(Kind::Quoted, at),
        b'x' | b'X' if n == b'\'' => quoted(Kind::Blob, at + 1),
        _ if word_start(c) => Token {
            kind: Kind::Word,
            at,
            len: b[at..].iter().take_while(|c| word_byte(**c)).count(),
        },
        _ if c.is_ascii_digit() || (c == b'.' && n.is_ascii_digit()) => number(b, at),
        _ => {
            let len = match (c, n) {
                (b'-', b'>') if rest(at + 2) == b'>' => 3,
                (b'-', b'>') | (b'<', b'>') => 2,
                (b'<' | b'>' | b'!' | b'=', b'=') => 2,
                (b'|', b'|') | (b'<', b'<') | (b'>', b'>') => 2,
                _ => 1,
            };
            Token {
                kind: Kind::Punct,
                at,
                len,
            }
        }
    })
}

/// All tokens of `sql`.
pub fn lex(sql: &str) -> Vec<Token> {
    let mut out: Vec<Token> = vec![];
    while let Some(t) = next(sql, out.last().map_or(0, Token::end)) {
        out.push(t);
    }
    out
}

/// End of a `CREATE TRIGGER` statement, whose body contains semicolons: it closes with `; END ;`.
fn trigger_end(sql: &str, mut t: Option<Token>) -> Result<usize, Error> {
    let (mut after_semicolon, mut closing) = (false, false);
    while let Some(k) = t {
        if k.kind == Kind::Bad {
            return Err(Error::Sql(k.at));
        }
        if closing && k.is(sql, ";") {
            return Ok(k.at);
        }
        closing = after_semicolon && k.is(sql, "END");
        after_semicolon = k.is(sql, ";");
        t = next(sql, k.end());
    }
    Ok(sql.len())
}

/// End of the statement whose first token is `first`. The error is a byte offset in the script.
pub fn statement_end(sql: &str, first: Token) -> Result<usize, Error> {
    if first.is(sql, "CREATE") {
        let second = next(sql, first.end());
        if second.is_some_and(|t| t.is(sql, "TRIGGER")) {
            return trigger_end(sql, second);
        }
    }
    let mut t = Some(first);
    while let Some(k) = t {
        if k.kind == Kind::Bad {
            return Err(Error::Sql(k.at));
        }
        if k.is(sql, ";") {
            return Ok(k.at);
        }
        t = next(sql, k.end());
    }
    Ok(sql.len())
}

/// Splits a script into statements. A lexical error ends the sequence, after the statements before
/// it have been yielded.
pub fn statements(sql: &str) -> impl Iterator<Item = Result<&str, Error>> {
    let mut at = Some(0);
    std::iter::from_fn(move || {
        let mut first = next(sql, at?)?;
        while first.is(sql, ";") {
            first = next(sql, first.end())?;
        }
        match statement_end(sql, first) {
            Ok(end) => {
                at = (end < sql.len()).then_some(end + 1);
                Some(Ok(&sql[first.at..end]))
            }
            Err(e) => {
                at = None;
                Some(Err(e))
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(s: &str) -> Vec<Result<&str, Error>> {
        statements(s).collect()
    }

    #[test]
    fn scripts_split_outside_literals_and_comments() {
        assert_eq!(
            split(" ; a ';' ; -- x;\n b /* ; */ c;;"),
            [Ok("a ';' "), Ok("b /* ; */ c")]
        );
        assert!(split("-- only\n/* c */ ;").is_empty());
        assert_eq!(split("a; 'x"), [Ok("a"), Err(Error::Sql(3))]);
        assert_eq!(split("a; /* x"), [Ok("a"), Err(Error::Sql(3))]);
    }

    #[test]
    fn trigger_bodies_stay_whole() {
        let t = "CREATE TRIGGER g AFTER INSERT ON t BEGIN SELECT CASE WHEN 1 THEN 2 END; DELETE FROM t; END";
        assert_eq!(split(&format!("{t}; SELECT 1")), [Ok(t), Ok("SELECT 1")]);
    }

    #[test]
    fn numbers_follow_sqlite_literals() {
        for (s, ok) in [
            ("1", true),
            ("1.", true),
            (".5e-3", true),
            ("1_000", true),
            ("0x1F", true),
            ("1e", false),
            ("0x", false),
            ("1.2.3", false),
            ("1a", false),
            ("1__0", false),
        ] {
            let t = next(s, 0).unwrap();
            assert_eq!(t.kind == Kind::Number && t.len == s.len(), ok, "{s}");
        }
    }

    #[test]
    fn quoted_names_unescape() {
        let q = |s: &str| next(s, 0).unwrap().unquoted(s);
        assert_eq!(q("\"a\"\"b\""), "a\"b");
        assert_eq!(q("[a\"b]"), "a\"b");
        assert_eq!(q("'it''s'"), "it's");
        assert_eq!(q("日本"), "日本");
    }
}
