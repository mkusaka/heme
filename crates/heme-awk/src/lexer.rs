//! Tokens. Regex literals are scanned on request because `/` is also division.

use crate::utf;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Eof,
    Newline,
    Number(f64),
    Str(Vec<u8>),
    Ident(String),
    /// An identifier directly followed by `(`.
    FuncIdent(String),
    /// A keyword or operator, by its canonical spelling.
    P(&'static str),
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub start: usize,
    pub line: u32,
}

#[derive(Debug)]
pub struct ParseError {
    pub line: u32,
    pub msg: String,
    /// The construct is forbidden by `-safe`.
    pub safe: bool,
}

pub fn err<T>(line: u32, msg: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError {
        line,
        msg: msg.into(),
        safe: false,
    })
}

const KEYWORDS: [&str; 18] = [
    "BEGIN", "END", "if", "else", "while", "do", "for", "in", "break", "continue", "delete",
    "function", "return", "next", "nextfile", "exit", "print", "printf",
];

/// Longest first, so that a prefix never wins.
const OPERATORS: [&str; 40] = [
    "||", "&&", "!=", "!~", "==", "<=", ">=", ">>", "++", "+=", "--", "-=", "*=", "/=", "%=", "^=",
    ";", ",", "(", ")", "{", "}", "[", "]", "$", "?", ":", "~", "|", "!", "=", "<", ">", "+", "-",
    "*", "/", "%", "^", "\0",
];

pub fn is_name(s: &[u8]) -> bool {
    !s.is_empty()
        && !s[0].is_ascii_digit()
        && s.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

#[derive(Clone, Copy)]
pub struct Lexer<'a> {
    pub src: &'a [u8],
    pub pos: usize,
    pub line: u32,
    pub posix: bool,
}

impl Lexer<'_> {
    fn at(&self, i: usize) -> u8 {
        self.src.get(i).copied().unwrap_or(0)
    }

    /// Length of a backslash-newline continuation at `i`, or 0.
    fn continuation(&self, i: usize) -> usize {
        match self.src.get(i..) {
            Some([b'\\', b'\n', ..]) => 2,
            Some([b'\\', b'\r', b'\n', ..]) => 3,
            _ => 0,
        }
    }

    pub fn next(&mut self) -> Result<Token, ParseError> {
        loop {
            match self.at(self.pos) {
                b' ' | b'\t' | b'\r' | 11 | 12 => self.pos += 1,
                b'\\' if self.continuation(self.pos) > 0 => {
                    self.pos += self.continuation(self.pos);
                    self.line += 1;
                }
                b'#' => {
                    let rest = &self.src[self.pos..];
                    self.pos += memchr::memchr(b'\n', rest).unwrap_or(rest.len());
                }
                _ => break,
            }
        }
        let (start, line) = (self.pos, self.line);
        let token = |tok| Ok(Token { tok, start, line });
        if start >= self.src.len() {
            return token(Tok::Eof);
        }
        let b = self.src[start];
        if b == b'\n' {
            self.pos += 1;
            self.line += 1;
            return token(Tok::Newline);
        }
        if b == b'"' {
            return token(Tok::Str(self.string(line)?));
        }
        if b.is_ascii_digit() || (b == b'.' && self.at(start + 1).is_ascii_digit()) {
            return token(Tok::Number(self.number()));
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            while matches!(self.at(self.pos), b'_' | b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z') {
                self.pos += 1;
            }
            let word = std::str::from_utf8(&self.src[start..self.pos]).expect("ASCII name");
            if let Some(k) = KEYWORDS.iter().find(|k| **k == word) {
                return token(Tok::P(k));
            }
            return token(match word {
                "getline" => Tok::P("getline"),
                "func" if !self.posix => Tok::P("function"),
                _ if self.at(self.pos) == b'(' => Tok::FuncIdent(word.into()),
                _ => Tok::Ident(word.into()),
            });
        }
        let rest = &self.src[start..];
        if !self.posix && rest.starts_with(b"**") {
            let assign = self.at(start + 2) == b'=';
            self.pos += 2 + usize::from(assign);
            return token(Tok::P(if assign { "^=" } else { "^" }));
        }
        if b == 0 {
            return err(line, "syntax error: unexpected character");
        }
        if let Some(op) = OPERATORS.iter().find(|op| rest.starts_with(op.as_bytes())) {
            self.pos += op.len();
            return token(Tok::P(op));
        }
        err(
            line,
            if b == b'&' {
                "syntax error: unexpected '&'"
            } else {
                "syntax error: unexpected character"
            },
        )
    }

    fn string(&mut self, line: u32) -> Result<Vec<u8>, ParseError> {
        let mut body = vec![];
        let mut i = self.pos + 1;
        loop {
            match self.src.get(i) {
                None | Some(b'\n') => return err(line, "non-terminated string"),
                Some(b'"') => break,
                Some(b'\\') => {
                    let skip = self.continuation(i);
                    if skip > 0 {
                        i += skip;
                        self.line += 1;
                    } else {
                        let end = (i + 2).min(self.src.len());
                        body.extend_from_slice(&self.src[i..end]);
                        i = end;
                    }
                }
                Some(b) => {
                    body.push(*b);
                    i += 1;
                }
            }
        }
        self.pos = i + 1;
        Ok(utf::unescape(&body, false))
    }

    fn number(&mut self) -> f64 {
        let start = self.pos;
        let digits = |lx: &mut Self| {
            while lx.at(lx.pos).is_ascii_digit() {
                lx.pos += 1;
            }
        };
        digits(self);
        if self.at(self.pos) == b'.' {
            self.pos += 1;
            digits(self);
        }
        if self.at(self.pos) | 32 == b'e' {
            let sign = usize::from(matches!(self.at(self.pos + 1), b'+' | b'-'));
            if self.at(self.pos + 1 + sign).is_ascii_digit() {
                self.pos += 1 + sign;
                digits(self);
            }
        }
        let text = std::str::from_utf8(&self.src[start..self.pos]).expect("ASCII number");
        text.parse().expect("scanned number")
    }

    /// Scans the regex literal whose opening slash is at `slash`. A slash inside brackets
    /// does not end it.
    pub fn regex(&mut self, slash: usize, line: u32) -> Result<Vec<u8>, ParseError> {
        const OPEN: &str = "non-terminated regular expression";
        let mut body = vec![];
        let mut i = slash + 1;
        // Offset just after the `[` of the open bracket expression, if any.
        let mut class = None;
        let mut named = 0;
        loop {
            let Some(&c) = self.src.get(i).filter(|b| **b != b'\n') else {
                return err(line, OPEN);
            };
            let next = self.at(i + 1);
            if c == b'\\' {
                if i + 1 >= self.src.len() || next == b'\n' {
                    return err(line, OPEN);
                }
                if next != b'/' {
                    body.push(b'\\');
                }
                body.push(next);
                i += 2;
                continue;
            }
            match class {
                None => {
                    if c == b'/' {
                        self.pos = i + 1;
                        return Ok(body);
                    }
                    if c == b'[' {
                        class = Some(i + 1);
                        named = 0;
                    }
                }
                Some(_) if named != 0 => {
                    if c == named && next == b']' {
                        named = 0;
                        body.push(c);
                        i += 1;
                    }
                }
                Some(open) => {
                    if c == b'[' && matches!(next, b':' | b'.' | b'=') {
                        named = next;
                        body.push(c);
                        i += 1;
                    } else if c == b']' && i != open && !(i == open + 1 && self.src[open] == b'^') {
                        class = None;
                    }
                }
            }
            body.push(self.src[i]);
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lex(src: &str) -> Vec<Tok> {
        let mut lx = Lexer {
            src: src.as_bytes(),
            pos: 0,
            line: 1,
            posix: false,
        };
        let mut v = vec![];
        loop {
            match lx.next().unwrap().tok {
                Tok::Eof => return v,
                t => v.push(t),
            }
        }
    }

    #[test]
    fn splits_operators_and_names() {
        assert_eq!(
            lex("a+++b"),
            [
                Tok::Ident("a".into()),
                Tok::P("++"),
                Tok::P("+"),
                Tok::Ident("b".into())
            ]
        );
        assert_eq!(
            lex("f(x) **= .5e3e"),
            [
                Tok::FuncIdent("f".into()),
                Tok::P("("),
                Tok::Ident("x".into()),
                Tok::P(")"),
                Tok::P("^="),
                Tok::Number(500.0),
                Tok::Ident("e".into()),
            ]
        );
        assert_eq!(
            lex("\"a\\\nb\" # c\n"),
            [Tok::Str(b"ab".into()), Tok::Newline]
        );
    }

    #[test]
    fn regex_ends_outside_brackets() {
        for (src, body) in [
            ("/a\\/b/", "a/b"),
            ("/[/]x/", "[/]x"),
            ("/[]/]/", "[]/]"),
            ("/[[:a/:]/]/", "[[:a/:]/]"),
        ] {
            let mut lx = Lexer {
                src: src.as_bytes(),
                pos: 0,
                line: 1,
                posix: false,
            };
            assert_eq!(lx.regex(0, 1).unwrap(), body.as_bytes(), "{src}");
        }
    }
}
